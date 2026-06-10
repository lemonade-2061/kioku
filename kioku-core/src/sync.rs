use crate::op::{Op, ReplicaId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One sync round: the client reports what it has (vv) and pushes ops
/// it believes the server lacks; the server replies likewise.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncRequest {
    pub vv: BTreeMap<ReplicaId, u64>,
    pub ops: Vec<Op>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncResponse {
    pub vv: BTreeMap<ReplicaId, u64>,
    pub ops: Vec<Op>,
}
