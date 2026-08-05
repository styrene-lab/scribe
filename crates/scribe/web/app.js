(() => {
  "use strict";

  const pathParts = location.pathname.split("/").filter(Boolean);
  const workspace = pathParts[0] === "workbench" && pathParts[1] ? decodeURIComponent(pathParts[1]) : "styrene-lab";
  const state = { items: [], selected: null, filter: "all", query: "", nextCursor: null };
  const byId = (id) => document.getElementById(id);

  byId("workspace-name").textContent = workspace;
  byId("search").addEventListener("input", (event) => { state.query = event.target.value.trim().toLowerCase(); renderList(); });
  byId("refresh").addEventListener("click", () => loadItems());
  byId("load-more").addEventListener("click", () => loadItems(true));
  document.querySelectorAll("[data-filter]").forEach((button) => button.addEventListener("click", () => {
    state.filter = button.dataset.filter;
    document.querySelectorAll("[data-filter]").forEach((candidate) => candidate.classList.toggle("active", candidate === button));
    renderList();
  }));

  function headers(includeMutationScope = false) {
    const result = { "Accept": "application/json" };
    // The trusted gateway strips browser-supplied identity headers and injects
    // authenticated values on the private hop to Scribe.
    if (includeMutationScope) result["Content-Type"] = "application/json";
    return result;
  }

  async function api(path, options = {}) {
    const response = await fetch(path, { credentials: "same-origin", ...options });
    const body = await response.json().catch(() => null);
    if (!response.ok) throw new Error(body?.error?.message || `Request failed (${response.status})`);
    return body;
  }

  function listUrl(more) {
    const params = new URLSearchParams({ limit: "100" });
    if (more && state.nextCursor) {
      params.set("cursor_updated_at", state.nextCursor.updated_at);
      params.set("cursor_id", state.nextCursor.id);
    }
    return `/api/v1/workspaces/${encodeURIComponent(workspace)}/work-items?${params}`;
  }

  async function loadItems(more = false) {
    setNotice("Loading current projection…");
    byId("refresh").disabled = true;
    try {
      const result = await api(listUrl(more), { headers: headers() });
      state.items = more ? state.items.concat(result.items) : result.items;
      state.nextCursor = result.next_cursor;
      const freshness = result.metadata.freshness;
      byId("freshness").textContent = `${freshness.stale ? "Stale" : "Current"} · observed ${relativeTime(freshness.observed_at)}`;
      byId("freshness").classList.toggle("stale", freshness.stale);
      setNotice(freshness.stale ? "The provider projection is stale. Last-known-good work remains visible." : "", freshness.stale ? "warn" : "");
      renderList();
    } catch (error) {
      setNotice(error.message, "error");
      renderList();
    } finally {
      byId("refresh").disabled = false;
    }
  }

  function visibleItems() {
    return state.items.filter((item) => {
      const lifecycle = item.lifecycle.toLowerCase();
      const matchesFilter = state.filter === "all" || lifecycle === state.filter;
      const haystack = `${item.title} ${item.kind} ${item.authority} ${item.lifecycle}`.toLowerCase();
      return matchesFilter && (!state.query || haystack.includes(state.query));
    });
  }

  function renderList() {
    const list = byId("work-list");
    list.replaceChildren();
    const visible = visibleItems();
    byId("count-all").textContent = state.items.length;
    byId("count-open").textContent = state.items.filter((item) => item.lifecycle.toLowerCase() === "open").length;
    byId("count-closed").textContent = state.items.filter((item) => item.lifecycle.toLowerCase() === "closed").length;
    byId("visible-count").textContent = `${visible.length} ${visible.length === 1 ? "item" : "items"}`;
    byId("load-more").hidden = !state.nextCursor;

    if (!visible.length) {
      const empty = document.createElement("li");
      empty.className = "notice";
      empty.textContent = state.items.length ? "No work matches the current filter." : "No projected work is available yet.";
      list.append(empty);
      return;
    }

    for (const item of visible) {
      const row = document.createElement("li");
      const button = document.createElement("button");
      button.type = "button";
      button.className = `work-item${state.selected?.id === item.id ? " selected" : ""}`;
      button.append(line("work-item-top", badge(item), staleLabel(item)));
      const title = document.createElement("span"); title.className = "work-title"; title.textContent = item.title; button.append(title);
      button.append(line("work-item-bottom", text(item.authority), text(`Observed ${relativeTime(item.observed_at)}`)));
      button.addEventListener("click", () => selectItem(item));
      row.append(button); list.append(row);
    }
  }

  async function selectItem(item) {
    state.selected = item; renderList();
    const detail = byId("detail"); detail.classList.remove("empty");
    byId("detail-title").textContent = item.title;
    byId("detail-meta").textContent = "Loading details…";
    byId("detail-body").textContent = "";
    try {
      const result = await api(`/api/v1/workspaces/${encodeURIComponent(workspace)}/work-items/${encodeURIComponent(item.id)}?include_body=true`, { headers: headers() });
      if (state.selected?.id !== item.id) return;
      renderDetail(result.item);
    } catch (error) {
      byId("detail-meta").textContent = error.message;
    }
  }

  function renderDetail(item) {
    state.selected = item;
    byId("detail-title").textContent = item.title;
    byId("detail-meta").textContent = `${item.lifecycle} · ${item.kind} · ${item.authority}`;
    const body = item.body?.state === "value" ? item.body.value : item.body?.state === "redacted_by_policy" ? "Body redacted by policy." : "No body available.";
    byId("detail-body").textContent = body;
    const tags = byId("detail-tags"); tags.replaceChildren(...item.tags.map((value) => { const tag = text(value); tag.className = "tag"; return tag; }));
    const fields = byId("detail-fields"); fields.replaceChildren();
    field(fields, "Assignee", item.assignee || "Unassigned"); field(fields, "Observed", new Date(item.observed_at).toLocaleString()); field(fields, "Authority", item.authority);
    const link = byId("canonical-link"); link.hidden = !item.canonical_url; if (item.canonical_url) link.href = item.canonical_url;
    const command = byId("state-command"); const lifecycle = item.lifecycle.toLowerCase();
    command.hidden = !(lifecycle === "open" || lifecycle === "closed"); command.textContent = lifecycle === "open" ? "Close item" : "Reopen item";
    command.onclick = () => setState(item, lifecycle === "open" ? "closed" : "open");
  }

  async function setState(item, lifecycle) {
    const command = byId("state-command"); command.disabled = true; command.textContent = "Updating…";
    try {
      await api(`/api/v1/workspaces/${encodeURIComponent(workspace)}/work-items/${encodeURIComponent(item.id)}/commands/set-state`, {
        method: "POST", headers: headers(true), body: JSON.stringify({ state: lifecycle })
      });
      setNotice(`Item is now ${lifecycle}. Projection refreshed.`);
      await loadItems();
      const refreshed = state.items.find((candidate) => candidate.id === item.id);
      if (refreshed) await selectItem(refreshed);
    } catch (error) {
      setNotice(error.message, "error"); renderDetail(item);
    } finally { command.disabled = false; }
  }

  function setNotice(message, kind = "") { const notice = byId("notice"); notice.hidden = !message; notice.className = `notice ${kind}`.trim(); notice.textContent = message; }
  function text(value) { const node = document.createElement("span"); node.textContent = value; return node; }
  function line(className, ...children) { const node = document.createElement("span"); node.className = className; node.append(...children); return node; }
  function badge(item) { const node = text(`${item.lifecycle} · ${item.kind}`); node.className = "badge"; return node; }
  function staleLabel(item) { const node = text(item.stale ? "Stale" : ""); node.className = "stale"; return node; }
  function field(list, name, value) { const term = document.createElement("dt"); term.textContent = name; const detail = document.createElement("dd"); detail.textContent = value; list.append(term, detail); }
  function relativeTime(value) { const seconds = Math.round((new Date(value).getTime() - Date.now()) / 1000); const formatter = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" }); const ranges = [[31536000,"year"],[2592000,"month"],[604800,"week"],[86400,"day"],[3600,"hour"],[60,"minute"]]; for (const [size, unit] of ranges) if (Math.abs(seconds) >= size) return formatter.format(Math.round(seconds / size), unit); return formatter.format(seconds, "second"); }

  loadItems();
})();
