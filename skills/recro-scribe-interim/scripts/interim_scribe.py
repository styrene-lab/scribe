#!/usr/bin/env python3
"""Deterministic git-backed fallback for the Recro Scribe interim skill."""

from __future__ import annotations

import argparse
import json
import os
import re
import tempfile
from datetime import date, datetime, timezone
from pathlib import Path
from typing import Any, Iterable

SCHEMA_VERSION = 1
ID_RE = re.compile(r"^[a-zA-Z0-9][a-zA-Z0-9._-]{0,127}$")
STATUSES = {"draft", "active", "completed", "cancelled", "archived"}
ACCESS_LEVELS = {"read-write", "read-only", "reference-only"}


class InterimError(Exception):
    pass


def emit(value: Any) -> None:
    print(json.dumps(value, indent=2, sort_keys=True))


def require_id(value: str, label: str = "id") -> str:
    if not ID_RE.fullmatch(value):
        raise InterimError(f"invalid {label}: use 1-128 letters, digits, '.', '_', or '-'")
    return value


def parse_timestamp(value: str) -> str:
    candidate = value[:-1] + "+00:00" if value.endswith("Z") else value
    try:
        parsed = datetime.fromisoformat(candidate)
    except ValueError as exc:
        raise InterimError(f"invalid ISO-8601 timestamp: {value}") from exc
    if parsed.tzinfo is None:
        raise InterimError("timestamp must include a timezone or trailing Z")
    return parsed.astimezone(timezone.utc).isoformat().replace("+00:00", "Z")


def parse_date(value: str) -> date:
    try:
        return date.fromisoformat(value)
    except ValueError as exc:
        raise InterimError(f"invalid ISO date: {value}") from exc


def data_dir(root: Path) -> Path:
    return root.resolve() / ".scribe-interim"


def ensure_within(root: Path, path: Path) -> None:
    base = root.resolve()
    resolved = path.resolve(strict=False)
    if resolved != base and base not in resolved.parents:
        raise InterimError(f"path escapes coordination root: {path}")


def atomic_write(path: Path, value: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    payload = json.dumps(value, indent=2, sort_keys=True) + "\n"
    fd, tmp_name = tempfile.mkstemp(prefix=f".{path.name}.", dir=path.parent)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            handle.write(payload)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(tmp_name, path)
        sync_directory(path.parent)
    finally:
        if os.path.exists(tmp_name):
            os.unlink(tmp_name)


def atomic_write_text(path: Path, payload: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(prefix=f".{path.name}.", dir=path.parent)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            handle.write(payload)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(tmp_name, path)
        sync_directory(path.parent)
    finally:
        if os.path.exists(tmp_name):
            os.unlink(tmp_name)


def sync_directory(directory: Path) -> None:
    directory_fd = os.open(directory, os.O_RDONLY)
    try:
        os.fsync(directory_fd)
    finally:
        os.close(directory_fd)


def load_json(path: Path) -> dict[str, Any]:
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError as exc:
        raise InterimError(f"missing record: {path}") from exc
    except json.JSONDecodeError as exc:
        raise InterimError(f"invalid JSON in {path}: {exc}") from exc
    if not isinstance(value, dict):
        raise InterimError(f"record must be a JSON object: {path}")
    return value


def manifest(root: Path) -> dict[str, Any]:
    value = load_json(data_dir(root) / "manifest.json")
    if value.get("schema_version") != SCHEMA_VERSION:
        raise InterimError(f"unsupported schema_version: {value.get('schema_version')!r}")
    return value


def record_path(root: Path, kind: str, record_id: str) -> Path:
    require_id(record_id)
    return data_dir(root) / kind / f"{record_id}.json"


def create_record(path: Path, value: dict[str, Any]) -> None:
    if path.exists():
        raise InterimError(f"record already exists: {path}")
    atomic_write(path, value)


def load_records(directory: Path) -> list[dict[str, Any]]:
    if not directory.exists():
        return []
    return [load_json(path) for path in sorted(directory.glob("*.json"))]


def command_init(args: argparse.Namespace) -> dict[str, Any]:
    require_id(args.workspace_id, "workspace-id")
    target = data_dir(args.root)
    ensure_within(args.root, target)
    path = target / "manifest.json"
    if path.exists():
        current = manifest(args.root)
        if current.get("workspace_id") != args.workspace_id:
            raise InterimError("existing workspace_id differs")
        return {"changed": False, "path": str(path), "manifest": current}
    value = {"schema_version": SCHEMA_VERSION, "workspace_id": args.workspace_id}
    atomic_write(path, value)
    return {"changed": True, "path": str(path), "manifest": value}


def command_partnership_add(args: argparse.Namespace) -> dict[str, Any]:
    manifest(args.root)
    require_id(args.id)
    if args.kind not in {"client", "internal"}:
        raise InterimError("partnership kind must be client or internal")
    value = {
        "schema_version": SCHEMA_VERSION,
        "id": args.id,
        "name": args.name,
        "kind": args.kind,
        "summary": args.summary,
        "stakeholders": [],
        "sows": [],
        "risks": [],
        "decisions": [],
    }
    path = record_path(args.root, "partnerships", args.id)
    create_record(path, value)
    return {"changed": True, "path": str(path), "partnership": value}


def command_engagement_add(args: argparse.Namespace) -> dict[str, Any]:
    manifest(args.root)
    require_id(args.id)
    require_id(args.partnership, "partnership")
    load_json(record_path(args.root, "partnerships", args.partnership))
    if args.status not in STATUSES:
        raise InterimError(f"invalid status: {args.status}")
    value = {
        "schema_version": SCHEMA_VERSION,
        "id": args.id,
        "partnership_id": args.partnership,
        "title": args.title,
        "summary": args.summary,
        "status": args.status,
        "sow_ids": args.sow,
        "owners": args.owner,
        "workstreams": [],
        "repositories": [],
    }
    path = record_path(args.root, "engagements", args.id)
    create_record(path, value)
    return {"changed": True, "path": str(path), "engagement": value}


def command_workstream_add(args: argparse.Namespace) -> dict[str, Any]:
    require_id(args.id)
    path = record_path(args.root, "engagements", args.engagement)
    engagement = load_json(path)
    if any(item["id"] == args.id for item in engagement["workstreams"]):
        raise InterimError(f"workstream already exists: {args.id}")
    engagement["workstreams"].append({"id": args.id, "title": args.title, "status": args.status})
    engagement["workstreams"].sort(key=lambda item: item["id"])
    atomic_write(path, engagement)
    return {"changed": True, "path": str(path), "workstream_id": args.id}


def command_repository_add(args: argparse.Namespace) -> dict[str, Any]:
    if args.access not in ACCESS_LEVELS:
        raise InterimError(f"invalid access level: {args.access}")
    path = record_path(args.root, "engagements", args.engagement)
    engagement = load_json(path)
    if args.workstream and not any(item["id"] == args.workstream for item in engagement["workstreams"]):
        raise InterimError(f"unknown workstream: {args.workstream}")
    if any(item["name"] == args.name for item in engagement["repositories"]):
        raise InterimError(f"repository already associated: {args.name}")
    engagement["repositories"].append(
        {"name": args.name, "url": args.url, "access": args.access, "workstream_id": args.workstream}
    )
    engagement["repositories"].sort(key=lambda item: item["name"])
    atomic_write(path, engagement)
    return {"changed": True, "path": str(path), "repository": args.name}


def command_activity_add(args: argparse.Namespace) -> dict[str, Any]:
    manifest(args.root)
    require_id(args.id)
    engagement = load_json(record_path(args.root, "engagements", args.engagement))
    if not args.work_item:
        raise InterimError("at least one --work-item is required")
    if args.workstream and not any(item["id"] == args.workstream for item in engagement["workstreams"]):
        raise InterimError(f"unknown workstream: {args.workstream}")
    known_repositories = {item["name"] for item in engagement["repositories"]}
    unknown = sorted(set(args.repository) - known_repositories)
    if unknown:
        raise InterimError(f"repositories are not associated with engagement: {', '.join(unknown)}")
    occurred_at = parse_timestamp(args.occurred_at)
    dt = datetime.fromisoformat(occurred_at.replace("Z", "+00:00"))
    value = {
        "schema_version": SCHEMA_VERSION,
        "id": args.id,
        "engagement_id": args.engagement,
        "partnership_id": engagement["partnership_id"],
        "workstream_id": args.workstream,
        "occurred_at": occurred_at,
        "author": args.author,
        "work_items": args.work_item,
        "stakeholder_interactions": args.stakeholder_interaction,
        "deliverables": args.deliverable,
        "notes": args.note,
        "repositories_touched": args.repository,
        "supersedes": args.supersedes,
    }
    path = data_dir(args.root) / "activities" / f"{dt.year:04d}" / f"{dt.month:02d}" / f"{dt.strftime('%Y%m%dT%H%M%SZ')}-{args.id}.json"
    ensure_within(args.root, path)
    create_record(path, value)
    return {"changed": True, "path": str(path), "activity": value}


def activities(root: Path) -> list[dict[str, Any]]:
    directory = data_dir(root) / "activities"
    if not directory.exists():
        return []
    return [load_json(path) for path in sorted(directory.rglob("*.json"))]


def select_activities(root: Path, engagement_id: str, start: str | None, end: str | None) -> list[dict[str, Any]]:
    start_date = parse_date(start) if start else None
    end_date = parse_date(end) if end else None
    if start_date and end_date and start_date > end_date:
        raise InterimError("start date must not be after end date")
    selected = []
    for item in activities(root):
        if item.get("engagement_id") != engagement_id:
            continue
        item_date = datetime.fromisoformat(item["occurred_at"].replace("Z", "+00:00")).date()
        if start_date and item_date < start_date:
            continue
        if end_date and item_date > end_date:
            continue
        selected.append(item)
    return sorted(selected, key=lambda item: (item["occurred_at"], item["id"]))


def command_list(args: argparse.Namespace) -> dict[str, Any]:
    manifest(args.root)
    if args.kind == "partnerships":
        records = load_records(data_dir(args.root) / "partnerships")
    else:
        records = load_records(data_dir(args.root) / "engagements")
        if args.partnership:
            records = [item for item in records if item["partnership_id"] == args.partnership]
    return {"source": "git-fallback", "kind": args.kind, "count": len(records), "records": records}


def command_activity_list(args: argparse.Namespace) -> dict[str, Any]:
    manifest(args.root)
    records = select_activities(args.root, args.engagement, args.start, args.end)
    return {"source": "git-fallback", "count": len(records), "records": records}


def bullet_section(lines: list[str], title: str, values: Iterable[str]) -> None:
    values = list(values)
    if not values:
        return
    lines.extend([f"## {title}", ""])
    lines.extend(f"- {value}" for value in values)
    lines.append("")


def command_report(args: argparse.Namespace) -> dict[str, Any]:
    manifest(args.root)
    engagement = load_json(record_path(args.root, "engagements", args.engagement))
    partnership = load_json(record_path(args.root, "partnerships", engagement["partnership_id"]))
    records = select_activities(args.root, args.engagement, args.start, args.end)
    title = "Weekly Action Report" if args.type == "war" else "Monthly Summary"
    lines = [f"# {title}: {engagement['title']}", "", f"**Partnership:** {partnership['name']}  ", f"**Period:** {args.start} to {args.end}  ", f"**Source:** git fallback (`.scribe-interim`)  ", ""]
    bullet_section(lines, "Work Performed", (value for item in records for value in item["work_items"]))
    bullet_section(lines, "Deliverables", (value for item in records for value in item["deliverables"]))
    bullet_section(lines, "Stakeholder Interactions", (value for item in records for value in item["stakeholder_interactions"]))
    bullet_section(lines, "Notes", (value for item in records for value in item["notes"]))
    lines.extend(["## Activity Evidence", ""])
    lines.extend(f"- {item['occurred_at']} — `{item['id']}` ({item['author']})" for item in records)
    lines.append("")
    output = Path(args.output)
    if not output.is_absolute():
        output = args.root.resolve() / output
    ensure_within(args.root, output)
    if output.exists() and not args.overwrite:
        raise InterimError(f"output exists; pass --overwrite: {output}")
    atomic_write_text(output, "\n".join(lines))
    return {"changed": True, "path": str(output), "activity_count": len(records)}


def command_validate(args: argparse.Namespace) -> dict[str, Any]:
    problems: list[str] = []
    try:
        current_manifest = manifest(args.root)
    except InterimError as exc:
        return {"valid": False, "problems": [str(exc)]}
    partnerships = {item.get("id"): item for item in load_records(data_dir(args.root) / "partnerships")}
    engagements = {item.get("id"): item for item in load_records(data_dir(args.root) / "engagements")}
    for record_id, item in partnerships.items():
        if not record_id or item.get("schema_version") != SCHEMA_VERSION:
            problems.append(f"invalid partnership record: {record_id!r}")
    for record_id, item in engagements.items():
        if not record_id or item.get("partnership_id") not in partnerships:
            problems.append(f"engagement {record_id!r} references unknown partnership")
        workstream_ids = [workstream.get("id") for workstream in item.get("workstreams", [])]
        if len(workstream_ids) != len(set(workstream_ids)):
            problems.append(f"engagement {record_id!r} has duplicate workstreams")
        known_workstreams = set(workstream_ids)
        names = [repo.get("name") for repo in item.get("repositories", [])]
        if len(names) != len(set(names)):
            problems.append(f"engagement {record_id!r} has duplicate repositories")
        for repository in item.get("repositories", []):
            workstream_id = repository.get("workstream_id")
            if workstream_id and workstream_id not in known_workstreams:
                problems.append(
                    f"engagement {record_id!r} repository {repository.get('name')!r} "
                    f"references unknown workstream {workstream_id!r}"
                )
    seen: set[str] = set()
    all_activities = activities(args.root)
    known_activity_ids = {item.get("id") for item in all_activities}
    for item in all_activities:
        activity_id = item.get("id")
        if activity_id in seen:
            problems.append(f"duplicate activity id: {activity_id}")
        seen.add(activity_id)
        engagement = engagements.get(item.get("engagement_id"))
        if engagement is None:
            problems.append(f"activity {activity_id!r} references unknown engagement")
            continue
        known = {repo["name"] for repo in engagement.get("repositories", [])}
        unknown = set(item.get("repositories_touched", [])) - known
        if unknown:
            problems.append(f"activity {activity_id!r} references unknown repositories: {sorted(unknown)}")
        workstream_id = item.get("workstream_id")
        known_workstreams = {
            workstream.get("id") for workstream in engagement.get("workstreams", [])
        }
        if workstream_id and workstream_id not in known_workstreams:
            problems.append(
                f"activity {activity_id!r} references unknown workstream {workstream_id!r}"
            )
        supersedes = item.get("supersedes")
        if supersedes and supersedes not in known_activity_ids:
            problems.append(
                f"activity {activity_id!r} supersedes unknown activity {supersedes!r}"
            )
    return {"valid": not problems, "workspace_id": current_manifest["workspace_id"], "problems": problems}


def parser() -> argparse.ArgumentParser:
    root = argparse.ArgumentParser(description=__doc__)
    root.add_argument("--root", type=Path, default=Path.cwd(), help="coordination repository root")
    commands = root.add_subparsers(dest="command", required=True)

    init = commands.add_parser("init")
    init.add_argument("--workspace-id", required=True)
    init.set_defaults(func=command_init)

    partnership = commands.add_parser("partnership-add")
    partnership.add_argument("--id", required=True)
    partnership.add_argument("--name", required=True)
    partnership.add_argument("--kind", default="client")
    partnership.add_argument("--summary")
    partnership.set_defaults(func=command_partnership_add)

    engagement = commands.add_parser("engagement-add")
    engagement.add_argument("--id", required=True)
    engagement.add_argument("--partnership", required=True)
    engagement.add_argument("--title", required=True)
    engagement.add_argument("--summary")
    engagement.add_argument("--status", choices=sorted(STATUSES), default="active")
    engagement.add_argument("--sow", action="append", default=[])
    engagement.add_argument("--owner", action="append", default=[])
    engagement.set_defaults(func=command_engagement_add)

    workstream = commands.add_parser("workstream-add")
    workstream.add_argument("--engagement", required=True)
    workstream.add_argument("--id", required=True)
    workstream.add_argument("--title", required=True)
    workstream.add_argument("--status", choices=sorted(STATUSES), default="active")
    workstream.set_defaults(func=command_workstream_add)

    repository = commands.add_parser("repository-add")
    repository.add_argument("--engagement", required=True)
    repository.add_argument("--name", required=True)
    repository.add_argument("--url", required=True)
    repository.add_argument("--access", choices=sorted(ACCESS_LEVELS), required=True)
    repository.add_argument("--workstream")
    repository.set_defaults(func=command_repository_add)

    activity = commands.add_parser("activity-add")
    activity.add_argument("--id", required=True)
    activity.add_argument("--engagement", required=True)
    activity.add_argument("--workstream")
    activity.add_argument("--occurred-at", required=True)
    activity.add_argument("--author", required=True)
    activity.add_argument("--work-item", action="append", default=[])
    activity.add_argument("--stakeholder-interaction", action="append", default=[])
    activity.add_argument("--deliverable", action="append", default=[])
    activity.add_argument("--note", action="append", default=[])
    activity.add_argument("--repository", action="append", default=[])
    activity.add_argument("--supersedes")
    activity.set_defaults(func=command_activity_add)

    list_command = commands.add_parser("list")
    list_command.add_argument("--kind", choices=["partnerships", "engagements"], required=True)
    list_command.add_argument("--partnership")
    list_command.set_defaults(func=command_list)

    activity_list = commands.add_parser("activity-list")
    activity_list.add_argument("--engagement", required=True)
    activity_list.add_argument("--start")
    activity_list.add_argument("--end")
    activity_list.set_defaults(func=command_activity_list)

    report = commands.add_parser("report")
    report.add_argument("--engagement", required=True)
    report.add_argument("--start", required=True)
    report.add_argument("--end", required=True)
    report.add_argument("--type", choices=["war", "monthly"], required=True)
    report.add_argument("--output", required=True)
    report.add_argument("--overwrite", action="store_true")
    report.set_defaults(func=command_report)

    validate = commands.add_parser("validate")
    validate.set_defaults(func=command_validate)
    return root


def main(argv: list[str] | None = None) -> int:
    args = parser().parse_args(argv)
    try:
        result = args.func(args)
        emit(result)
        return 0 if result.get("valid", True) else 1
    except InterimError as exc:
        emit({"error": str(exc)})
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
