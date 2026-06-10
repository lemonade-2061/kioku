use serde::{Deserialize, Serialize};
use std::fmt;

pub type ReplicaId = u32;
pub type NoteId = String;

/// Globally unique operation ID. Ordering (lamport, then replica as
/// tiebreak) is the total order all replicas agree on.
#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize,
)]
pub struct OpId {
    pub lamport: u64,
    pub replica: ReplicaId,
}

impl fmt::Display for OpId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@{}", self.lamport, self.replica)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OpKind {
    CreateNote,
    DeleteNote,
    SetTitle {
        title: String,
    },
    /// Insert one character after `parent` (None = head of note).
    /// `ch` is a String for JSON portability but holds one Unicode scalar.
    Insert {
        parent: Option<OpId>,
        ch: String,
    },
    /// Tombstone the element created by the Insert with id `target`.
    Remove {
        target: OpId,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Op {
    pub id: OpId,
    /// Per-replica contiguous sequence number (1, 2, 3, ...) used by
    /// version-vector sync. Unlike lamport it never skips.
    pub seq: u64,
    pub note: NoteId,
    pub kind: OpKind,
}
