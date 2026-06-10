//! wasm-bindgen wrapper around kioku-core for the web client.
//! The API is string-in/string-out (JSON) to keep the JS boundary
//! simple; the browser side persists the op log in localStorage.

use kioku_core::{Op, Store, SyncRequest, SyncResponse};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
struct SyncOutcome {
    vv: std::collections::BTreeMap<u32, u64>,
    pulled: usize,
}

#[wasm_bindgen]
pub struct WasmStore {
    inner: Store,
}

#[wasm_bindgen]
impl WasmStore {
    /// `oplog_json` is a JSON array of ops (pass "[]" on first run).
    #[wasm_bindgen(constructor)]
    pub fn new(replica: u32, oplog_json: &str) -> Result<WasmStore, JsError> {
        let ops: Vec<Op> = serde_json::from_str(oplog_json)
            .map_err(|e| JsError::new(&format!("bad oplog: {e}")))?;
        Ok(WasmStore { inner: Store::load(replica, ops) })
    }

    /// JSON array of {id, title, text} for live notes.
    pub fn notes(&self) -> String {
        #[derive(Serialize)]
        struct N {
            id: String,
            title: String,
            text: String,
        }
        let notes: Vec<N> = self
            .inner
            .summaries()
            .into_iter()
            .map(|s| N { id: s.id, title: s.title, text: s.text })
            .collect();
        serde_json::to_string(&notes).unwrap()
    }

    pub fn create_note(&mut self, title: &str) -> String {
        let (id, _) = self.inner.create_note(title);
        id
    }

    pub fn set_text(&mut self, note: &str, text: &str) {
        let note = note.to_string();
        if self.inner.contains(&note) {
            self.inner.set_text(&note, text);
        }
    }

    pub fn set_title(&mut self, note: &str, title: &str) {
        let note = note.to_string();
        if self.inner.contains(&note) {
            self.inner.set_title(&note, title);
        }
    }

    pub fn delete_note(&mut self, note: &str) {
        let note = note.to_string();
        if self.inner.contains(&note) {
            self.inner.delete_note(&note);
        }
    }

    pub fn text(&self, note: &str) -> String {
        self.inner.text(&note.to_string()).unwrap_or_default()
    }

    /// Full op log for persistence.
    pub fn oplog_json(&self) -> String {
        serde_json::to_string(self.inner.all_ops()).unwrap()
    }

    /// Body for POST /api/sync. `server_vv_json` is the server version
    /// vector cached from the previous sync ("{}" initially).
    pub fn sync_request_json(&self, server_vv_json: &str) -> Result<String, JsError> {
        let server_vv = serde_json::from_str(server_vv_json)
            .map_err(|e| JsError::new(&format!("bad vv: {e}")))?;
        let req = SyncRequest {
            vv: self.inner.version_vector(),
            ops: self.inner.ops_since(&server_vv),
        };
        Ok(serde_json::to_string(&req).unwrap())
    }

    /// Apply the server response; returns {vv, pulled} as JSON. Cache
    /// `vv` and pass it to the next sync_request_json call.
    pub fn apply_sync_response(&mut self, resp_json: &str) -> Result<String, JsError> {
        let resp: SyncResponse = serde_json::from_str(resp_json)
            .map_err(|e| JsError::new(&format!("bad response: {e}")))?;
        let pulled = self.inner.receive(&resp.ops);
        Ok(serde_json::to_string(&SyncOutcome { vv: resp.vv, pulled }).unwrap())
    }
}
