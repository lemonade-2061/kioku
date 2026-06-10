use crate::op::OpId;
use std::collections::HashMap;

struct Elem {
    ch: String,
    deleted: bool,
}

/// One note: an RGA (Replicated Growable Array) of characters plus
/// LWW title and a delete tombstone.
///
/// The RGA is stored as a tree: every element remembers which element
/// it was inserted after (its parent; None = head). Siblings under the
/// same parent are kept in descending OpId order, and the document
/// order is a depth-first walk. This makes concurrent inserts converge
/// identically on every replica without interleaving runs of text.
pub struct NoteDoc {
    pub title: String,
    title_ts: Option<OpId>,
    pub deleted: bool,
    elems: HashMap<OpId, Elem>,
    children: HashMap<Option<OpId>, Vec<OpId>>,
}

impl NoteDoc {
    pub fn new() -> Self {
        NoteDoc {
            title: String::new(),
            title_ts: None,
            deleted: false,
            elems: HashMap::new(),
            children: HashMap::new(),
        }
    }

    pub fn has_elem(&self, id: &OpId) -> bool {
        self.elems.contains_key(id)
    }

    pub fn integrate_insert(&mut self, id: OpId, parent: Option<OpId>, ch: String) {
        self.elems.insert(id, Elem { ch, deleted: false });
        let siblings = self.children.entry(parent).or_default();
        let pos = siblings.partition_point(|s| *s > id);
        siblings.insert(pos, id);
    }

    pub fn remove(&mut self, target: &OpId) {
        if let Some(e) = self.elems.get_mut(target) {
            e.deleted = true;
        }
    }

    pub fn set_title(&mut self, ts: OpId, title: String) {
        if self.title_ts.map_or(true, |cur| ts > cur) {
            self.title = title;
            self.title_ts = Some(ts);
        }
    }

    /// All element IDs in document order (tombstones included).
    /// Iterative DFS — a long note is a deep parent chain and would
    /// overflow the stack if done recursively (and the Kotlin port has
    /// a far smaller stack to work with).
    fn ordered_ids(&self) -> Vec<OpId> {
        let mut out = Vec::with_capacity(self.elems.len());
        let mut stack: Vec<OpId> = match self.children.get(&None) {
            Some(kids) => kids.iter().rev().cloned().collect(),
            None => Vec::new(),
        };
        while let Some(id) = stack.pop() {
            out.push(id);
            if let Some(kids) = self.children.get(&Some(id)) {
                stack.extend(kids.iter().rev());
            }
        }
        out
    }

    /// Visible (non-tombstoned) element IDs in document order.
    pub fn visible_ids(&self) -> Vec<OpId> {
        self.ordered_ids()
            .into_iter()
            .filter(|id| !self.elems[id].deleted)
            .collect()
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        for id in self.ordered_ids() {
            let e = &self.elems[&id];
            if !e.deleted {
                out.push_str(&e.ch);
            }
        }
        out
    }

    /// Characters currently visible, used for diffing local edits.
    pub fn visible_chars(&self) -> Vec<char> {
        self.text().chars().collect()
    }
}
