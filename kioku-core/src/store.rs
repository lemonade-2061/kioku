use crate::doc::NoteDoc;
use crate::op::{NoteId, Op, OpId, OpKind, ReplicaId};
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
pub struct NoteSummary {
    pub id: NoteId,
    pub title: String,
    pub text: String,
}

/// A replica: the full op log plus the materialized notes.
pub struct Store {
    pub replica: ReplicaId,
    lamport: u64,
    next_seq: u64,
    ops: Vec<Op>,
    seen: HashSet<OpId>,
    notes: BTreeMap<NoteId, NoteDoc>,
    /// Ops received whose causal dependencies (parent element, note
    /// creation) have not arrived yet. Retried after every apply.
    pending: Vec<Op>,
    vv: BTreeMap<ReplicaId, u64>,
}

impl Store {
    pub fn new(replica: ReplicaId) -> Self {
        Store {
            replica,
            lamport: 0,
            next_seq: 0,
            ops: Vec::new(),
            seen: HashSet::new(),
            notes: BTreeMap::new(),
            pending: Vec::new(),
            vv: BTreeMap::new(),
        }
    }

    /// Rebuild a replica from a persisted op log.
    pub fn load(replica: ReplicaId, ops: Vec<Op>) -> Self {
        let mut store = Store::new(replica);
        store.receive(&ops);
        // Continue our own numbering where the log left off.
        store.next_seq = store.vv.get(&replica).copied().unwrap_or(0);
        store
    }

    // ----- local edits (each returns the ops to persist / sync) -----

    fn next_op(&mut self, note: NoteId, kind: OpKind) -> Op {
        self.lamport += 1;
        self.next_seq += 1;
        let op = Op {
            id: OpId { lamport: self.lamport, replica: self.replica },
            seq: self.next_seq,
            note,
            kind,
        };
        let applied = self.ingest(op.clone());
        debug_assert!(applied, "local op must always apply");
        op
    }

    pub fn create_note(&mut self, title: &str) -> (NoteId, Vec<Op>) {
        self.lamport += 1;
        let note_id = format!("{:x}.{:x}", self.lamport, self.replica);
        let mut ops = vec![self.next_op(note_id.clone(), OpKind::CreateNote)];
        if !title.is_empty() {
            ops.push(self.next_op(
                note_id.clone(),
                OpKind::SetTitle { title: title.to_string() },
            ));
        }
        (note_id, ops)
    }

    pub fn set_title(&mut self, note: &NoteId, title: &str) -> Op {
        self.next_op(note.clone(), OpKind::SetTitle { title: title.to_string() })
    }

    pub fn delete_note(&mut self, note: &NoteId) -> Op {
        self.next_op(note.clone(), OpKind::DeleteNote)
    }

    /// Insert `ch` so it becomes the element at visible position `pos`.
    pub fn insert_at(&mut self, note: &NoteId, pos: usize, ch: char) -> Op {
        let visible = self.notes[note].visible_ids();
        assert!(pos <= visible.len(), "insert position out of range");
        let parent = if pos == 0 { None } else { Some(visible[pos - 1]) };
        self.next_op(note.clone(), OpKind::Insert { parent, ch: ch.to_string() })
    }

    /// Tombstone the element at visible position `pos`.
    pub fn delete_at(&mut self, note: &NoteId, pos: usize) -> Op {
        let visible = self.notes[note].visible_ids();
        assert!(pos < visible.len(), "delete position out of range");
        self.next_op(note.clone(), OpKind::Remove { target: visible[pos] })
    }

    /// Replace the note body, emitting minimal-ish ops: trim common
    /// prefix/suffix, delete the changed middle, insert the new middle.
    pub fn set_text(&mut self, note: &NoteId, new_text: &str) -> Vec<Op> {
        let old: Vec<char> = self.notes[note].visible_chars();
        let new: Vec<char> = new_text.chars().collect();
        let (start, del_count, inserted) = crate::diff::splice(&old, &new);

        let mut ops = Vec::new();
        for _ in 0..del_count {
            ops.push(self.delete_at(note, start));
        }
        for (i, ch) in inserted.iter().enumerate() {
            ops.push(self.insert_at(note, start + i, *ch));
        }
        ops
    }

    // ----- remote ops -----

    /// Apply ops from another replica. Duplicates are skipped; ops with
    /// unmet dependencies wait in the pending buffer. Returns how many
    /// ops were newly accepted (including buffered ones).
    pub fn receive(&mut self, ops: &[Op]) -> usize {
        let mut accepted = 0;
        for op in ops {
            if self.seen.contains(&op.id) {
                continue;
            }
            accepted += 1;
            self.ingest(op.clone());
        }
        accepted
    }

    /// Record one op and try to apply it (and anything it unblocks).
    /// Returns false if the op went to the pending buffer.
    fn ingest(&mut self, op: Op) -> bool {
        self.seen.insert(op.id);
        self.lamport = self.lamport.max(op.id.lamport);
        let entry = self.vv.entry(op.id.replica).or_insert(0);
        *entry = (*entry).max(op.seq);
        self.ops.push(op.clone());

        if self.try_apply(&op) {
            self.drain_pending();
            true
        } else {
            self.pending.push(op);
            false
        }
    }

    fn drain_pending(&mut self) {
        loop {
            let mut progressed = false;
            let mut i = 0;
            while i < self.pending.len() {
                if self.try_apply(&self.pending[i].clone()) {
                    self.pending.remove(i);
                    progressed = true;
                } else {
                    i += 1;
                }
            }
            if !progressed {
                break;
            }
        }
    }

    fn try_apply(&mut self, op: &Op) -> bool {
        match &op.kind {
            OpKind::CreateNote => {
                self.notes.entry(op.note.clone()).or_insert_with(NoteDoc::new);
                true
            }
            OpKind::DeleteNote => match self.notes.get_mut(&op.note) {
                Some(doc) => {
                    doc.deleted = true;
                    true
                }
                None => false,
            },
            OpKind::SetTitle { title } => match self.notes.get_mut(&op.note) {
                Some(doc) => {
                    doc.set_title(op.id, title.clone());
                    true
                }
                None => false,
            },
            OpKind::Insert { parent, ch } => match self.notes.get_mut(&op.note) {
                Some(doc) => {
                    if let Some(p) = parent {
                        if !doc.has_elem(p) {
                            return false;
                        }
                    }
                    doc.integrate_insert(op.id, *parent, ch.clone());
                    true
                }
                None => false,
            },
            OpKind::Remove { target } => match self.notes.get_mut(&op.note) {
                Some(doc) => {
                    if !doc.has_elem(target) {
                        return false;
                    }
                    doc.remove(target);
                    true
                }
                None => false,
            },
        }
    }

    // ----- sync bookkeeping -----

    pub fn version_vector(&self) -> BTreeMap<ReplicaId, u64> {
        self.vv.clone()
    }

    /// Ops the peer with version vector `vv` has not seen, in
    /// per-replica seq order (the order receive() expects).
    pub fn ops_since(&self, vv: &BTreeMap<ReplicaId, u64>) -> Vec<Op> {
        let mut out: Vec<Op> = self
            .ops
            .iter()
            .filter(|op| op.seq > vv.get(&op.id.replica).copied().unwrap_or(0))
            .cloned()
            .collect();
        out.sort_by_key(|op| (op.id.replica, op.seq));
        out
    }

    pub fn all_ops(&self) -> &[Op] {
        &self.ops
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    // ----- queries -----

    pub fn note_ids(&self) -> Vec<NoteId> {
        self.notes
            .iter()
            .filter(|(_, d)| !d.deleted)
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn summaries(&self) -> Vec<NoteSummary> {
        self.notes
            .iter()
            .filter(|(_, d)| !d.deleted)
            .map(|(id, d)| NoteSummary {
                id: id.clone(),
                title: d.title.clone(),
                text: d.text(),
            })
            .collect()
    }

    pub fn text(&self, note: &NoteId) -> Option<String> {
        self.notes.get(note).map(|d| d.text())
    }

    pub fn title(&self, note: &NoteId) -> Option<String> {
        self.notes.get(note).map(|d| d.title.clone())
    }

    pub fn contains(&self, note: &NoteId) -> bool {
        self.notes.get(note).map_or(false, |d| !d.deleted)
    }
}
