#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
compose_file="$root/deploy/drill/compose.yaml"
project=scribe-drill
admin=drill-admin
password=${SCRIBE_DRILL_ADMIN_PASSWORD:-scribe-drill-admin-password}
workspace_id=11111111-1111-4111-8111-111111111111
installation_id=22222222-2222-4222-8222-222222222222
binding_id=33333333-3333-4333-8333-333333333333

compose() {
  local -a command
  read -r -a command <<<"${COMPOSE_COMMAND:-podman compose}"
  "${command[@]}" --project-name "$project" --file "$compose_file" "$@"
}
container_port() {
  local container=$1
  local port=$2
  if [[ ${COMPOSE_COMMAND:-podman compose} == docker* ]]; then
    docker port "$container" "$port"
  else
    podman port "$container" "$port"
  fi
}
fail() {
  compose ps >&2 || true
  compose logs --no-color scribe >&2 || true
  compose logs --no-color forgejo >&2 || true
}
cleanup() {
  SCRIBE_DRILL_FORGEJO_TOKEN=${SCRIBE_DRILL_FORGEJO_TOKEN:-cleanup} compose down --volumes --remove-orphans >/dev/null 2>&1 || true
}
trap 'status=$?; if (( status != 0 )); then fail; fi; cleanup; exit $status' EXIT
export SCRIBE_DRILL_FORGEJO_TOKEN=bootstrap-pending
cleanup
compose up --detach postgres forgejo

for _ in $(seq 1 90); do
  if compose exec -T forgejo curl --fail --silent http://127.0.0.1:3000/api/healthz >/dev/null 2>&1; then break; fi
  sleep 1
done
compose exec -T forgejo forgejo admin user create --username "$admin" --password "$password" --email drill@example.invalid --admin --must-change-password=false

forgejo_port=$(container_port "${project}_forgejo_1" 3000/tcp | sed 's/.*://')
forgejo=http://127.0.0.1:"$forgejo_port"
api="$forgejo/api/v1"
auth=(-u "$admin:$password" -H 'Content-Type: application/json')

token=$(curl --fail --silent "${auth[@]}" -X POST "$api/users/$admin/tokens" \
  -d '{"name":"scribe-drill","scopes":["write:repository","write:issue"]}' | python3 -c 'import json,sys; print(json.load(sys.stdin)["sha1"])')
export SCRIBE_DRILL_FORGEJO_TOKEN=$token
curl --fail --silent "${auth[@]}" -X POST "$api/user/repos" -d '{"name":"recovery-drill","private":true,"auto_init":false}' >/dev/null

work=$(mktemp -d)
git -C "$work" init --initial-branch=main >/dev/null
git -C "$work" config user.name 'Scribe Drill'
git -C "$work" config user.email drill@example.invalid
printf '# Recovery drill\n' >"$work/README.md"
printf 'fixture-v1\n' >"$work/fixture.txt"
git -C "$work" add README.md fixture.txt
git -C "$work" commit -m 'seed recovery drill' >/dev/null
git -C "$work" tag v0.1.0-drill
git -C "$work" remote add origin "http://$admin:$password@127.0.0.1:$forgejo_port/$admin/recovery-drill.git"
git -C "$work" push --quiet origin main --tags
commit=$(git -C "$work" rev-parse HEAD)
clone=$(mktemp -d); rmdir "$clone"
git clone --quiet "http://$admin:$password@127.0.0.1:$forgejo_port/$admin/recovery-drill.git" "$clone"
test "$(git -C "$clone" rev-parse HEAD)" = "$commit"
test "$(cat "$clone/fixture.txt")" = fixture-v1

issue=$(curl --fail --silent -H "Authorization: token $token" -H 'Content-Type: application/json' \
  -X POST "$api/repos/$admin/recovery-drill/issues" -d '{"title":"Recovery drill work item","body":"deterministic drill fixture"}')
issue_number=$(printf '%s' "$issue" | python3 -c 'import json,sys; print(json.load(sys.stdin)["number"])')

compose exec -T postgres psql -U scribe -d scribe -v ON_ERROR_STOP=1 <<SQL
CREATE TABLE IF NOT EXISTS bootstrap_guard(value integer);
SQL
compose run --rm --no-deps scribe migrate
compose exec -T postgres psql -U scribe -d scribe -v ON_ERROR_STOP=1 <<SQL
INSERT INTO workspaces(id,slug,display_name) VALUES ('$workspace_id','recovery-drill','Recovery Drill');
INSERT INTO provider_installations(workspace_id,id,provider_kind,base_url,credential_ref,native_account_id,display_name)
VALUES ('$workspace_id','$installation_id','forgejo','http://forgejo:3000','SCRIBE_DRILL_FORGEJO_TOKEN','1','Forgejo Drill');
INSERT INTO repository_bindings(workspace_id,id,installation_id,native_repository_id,owner,name,canonical_url)
VALUES ('$workspace_id','$binding_id','$installation_id','1','$admin','recovery-drill','http://forgejo:3000/$admin/recovery-drill');
SQL
compose up --detach scribe
scribe_port=$(container_port "${project}_scribe_1" 3000/tcp | sed 's/.*://')
scribe=http://127.0.0.1:"$scribe_port"
for _ in $(seq 1 120); do
  curl --fail --silent "$scribe/health/ready" >/dev/null 2>&1 && break
  sleep 1
done
if ! curl --fail --silent "$scribe/health/ready" >/dev/null; then
  compose logs scribe >&2 || true
  printf '%s\n' 'Scribe did not become ready' >&2
  exit 1
fi

if ! curl --fail-with-body --silent --show-error -X POST \
  -H 'X-Scribe-Subject: user:recovery-operator' \
  "$scribe/api/v1/workspaces/$workspace_id/repositories/$binding_id/refresh" >/tmp/scribe-drill-refresh.json; then
  cat /tmp/scribe-drill-refresh.json >&2 || true
  compose logs scribe >&2 || true
  printf '%s\n' 'repository refresh failed' >&2
  exit 1
fi
work_item_id=$(compose exec -T postgres psql -U scribe -d scribe -Atc "select id from current_work_items where workspace_id='$workspace_id' limit 1")
test -n "$work_item_id"

if curl --silent --output /dev/null --write-out '%{http_code}' -X POST -H 'Content-Type: application/json' -d '{"state":"closed"}' "$scribe/api/v1/workspaces/$workspace_id/work-items/$work_item_id/commands/set-state" | grep -vq '^401$'; then exit 1; fi
curl --fail --silent -X POST -H 'Content-Type: application/json' -H 'X-Scribe-Subject: user:recovery-operator' -H 'X-Scribe-Capabilities: work:state:set' -d '{"state":"closed"}' "$scribe/api/v1/workspaces/$workspace_id/work-items/$work_item_id/commands/set-state" >/tmp/scribe-drill-command.json
state=$(curl --fail --silent -H "Authorization: token $token" "$api/repos/$admin/recovery-drill/issues/$issue_number" | python3 -c 'import json,sys; print(json.load(sys.stdin)["state"])')
test "$state" = closed
compose exec -T postgres psql -U scribe -d scribe -Atc "select outcome||':'||actor_subject from work_command_audit_events where workspace_id='$workspace_id' order by occurred_at desc limit 1" | grep -q '^succeeded:user:recovery-operator$'

python3 - <<PY
import json
print(json.dumps({"result":"passed","commit":"$commit","issue_number":$issue_number,"work_item_id":"$work_item_id","forgejo_state":"$state"}, indent=2))
PY
