import init, { WasmStore } from "./pkg/kioku_wasm.js";

const LS_OPLOG = "kioku.oplog";
const LS_REPLICA = "kioku.replica";
const LS_SERVER_VV = "kioku.server_vv";

let store;
let currentId = null;
let dirty = false;

const $ = (id) => document.getElementById(id);

function replicaId() {
  let r = localStorage.getItem(LS_REPLICA);
  if (!r) {
    // Random nonzero u32; 0 is reserved for the server.
    r = String(Math.max(1, Math.floor(Math.random() * 0xffffffff)));
    localStorage.setItem(LS_REPLICA, r);
  }
  return Number(r);
}

function persist() {
  localStorage.setItem(LS_OPLOG, store.oplog_json());
}

function renderList() {
  const notes = JSON.parse(store.notes());
  const sidebar = $("sidebar");
  sidebar.innerHTML = "";
  for (const n of notes) {
    const div = document.createElement("div");
    div.className = "note-item" + (n.id === currentId ? " active" : "");
    const t = document.createElement("div");
    t.className = "t";
    t.textContent = n.title || "(無題)";
    const p = document.createElement("div");
    p.className = "p";
    p.textContent = (n.text.split("\n")[0] || "").slice(0, 40);
    div.append(t, p);
    div.onclick = () => openNote(n.id);
    sidebar.append(div);
  }
  if (currentId && !notes.some((n) => n.id === currentId)) {
    closeNote();
  }
}

function openNote(id) {
  flushEdits();
  currentId = id;
  const notes = JSON.parse(store.notes());
  const n = notes.find((x) => x.id === id);
  if (!n) return;
  $("title-input").value = n.title;
  $("body-input").value = n.text;
  $("editor-pane").classList.remove("hidden");
  $("empty").classList.add("hidden");
  renderList();
}

function closeNote() {
  currentId = null;
  $("editor-pane").classList.add("hidden");
  $("empty").classList.remove("hidden");
}

/* Edits are diffed into CRDT ops on input, debounced via the dirty
   flag so typing stays cheap. */
function flushEdits() {
  if (!currentId || !dirty) return;
  store.set_title(currentId, $("title-input").value);
  store.set_text(currentId, $("body-input").value);
  persist();
  dirty = false;
}

async function sync() {
  flushEdits();
  const status = $("sync-status");
  status.textContent = "同期中…";
  try {
    const serverVv = localStorage.getItem(LS_SERVER_VV) || "{}";
    const body = store.sync_request_json(serverVv);
    const res = await fetch("/api/sync", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body,
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const outcome = JSON.parse(store.apply_sync_response(await res.text()));
    localStorage.setItem(LS_SERVER_VV, JSON.stringify(outcome.vv));
    persist();
    if (currentId) {
      // Refresh the open note with merged remote edits.
      const n = JSON.parse(store.notes()).find((x) => x.id === currentId);
      if (n && document.activeElement !== $("body-input")) {
        $("title-input").value = n.title;
        $("body-input").value = n.text;
      }
    }
    renderList();
    status.textContent = `同期完了 (${outcome.pulled}件受信) ${new Date().toLocaleTimeString()}`;
  } catch (e) {
    status.textContent = `同期失敗: ${e.message}`;
  }
}

async function main() {
  await init();
  store = new WasmStore(replicaId(), localStorage.getItem(LS_OPLOG) || "[]");

  $("new-btn").onclick = () => {
    flushEdits();
    const id = store.create_note("新しいメモ");
    persist();
    openNote(id);
    $("title-input").select();
  };
  $("del-btn").onclick = () => {
    if (!currentId) return;
    if (!confirm("このメモを削除しますか？")) return;
    store.delete_note(currentId);
    persist();
    closeNote();
    renderList();
  };
  $("sync-btn").onclick = sync;
  for (const id of ["title-input", "body-input"]) {
    $(id).addEventListener("input", () => {
      dirty = true;
    });
    $(id).addEventListener("blur", () => {
      flushEdits();
      renderList();
    });
  }
  // Periodic background flush + sync.
  setInterval(() => {
    flushEdits();
  }, 2000);
  setInterval(sync, 15000);

  renderList();
  sync();
}

main();
