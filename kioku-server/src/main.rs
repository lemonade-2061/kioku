use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use kioku_core::{Op, Store, SyncRequest, SyncResponse};
use rusqlite::Connection;
use std::sync::{Arc, Mutex};
use tower_http::services::ServeDir;

/// Server replica id. The server never authors ops itself; clients
/// pick random nonzero ids.
const SERVER_REPLICA: u32 = 0;

struct AppState {
    store: Store,
    db: Connection,
}

type Shared = Arc<Mutex<AppState>>;

#[tokio::main]
async fn main() {
    let data_dir = std::env::var("KIOKU_DATA").unwrap_or_else(|_| "./data".into());
    std::fs::create_dir_all(&data_dir).expect("create data dir");
    let db = Connection::open(format!("{data_dir}/kioku.db")).expect("open sqlite");
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS ops (
            replica INTEGER NOT NULL,
            seq     INTEGER NOT NULL,
            json    TEXT    NOT NULL,
            PRIMARY KEY (replica, seq)
        )",
    )
    .expect("create schema");

    let ops: Vec<Op> = db
        .prepare("SELECT json FROM ops ORDER BY replica, seq")
        .expect("prepare")
        .query_map([], |row| row.get::<_, String>(0))
        .expect("query")
        .map(|s| serde_json::from_str(&s.expect("row")).expect("op json"))
        .collect();
    let mut store = Store::new(SERVER_REPLICA);
    store.receive(&ops);
    println!("loaded {} ops, {} notes", ops.len(), store.note_ids().len());

    let state: Shared = Arc::new(Mutex::new(AppState { store, db }));
    let static_dir = std::env::var("KIOKU_STATIC").unwrap_or_else(|_| "./static".into());

    let app = Router::new()
        .route("/api/sync", post(sync))
        .route("/api/health", get(|| async { "ok" }))
        .fallback_service(ServeDir::new(static_dir))
        .with_state(state);

    let addr = std::env::var("KIOKU_ADDR").unwrap_or_else(|_| "0.0.0.0:8765".into());
    let listener = tokio::net::TcpListener::bind(&addr).await.expect("bind");
    println!("kioku-server listening on {addr}");
    axum::serve(listener, app).await.expect("serve");
}

async fn sync(State(state): State<Shared>, Json(req): Json<SyncRequest>) -> Json<SyncResponse> {
    let mut s = state.lock().expect("state lock");

    for op in &req.ops {
        s.db
            .execute(
                "INSERT OR IGNORE INTO ops (replica, seq, json) VALUES (?1, ?2, ?3)",
                (
                    op.id.replica,
                    op.seq,
                    serde_json::to_string(op).expect("serialize op"),
                ),
            )
            .expect("persist op");
    }
    let accepted = s.store.receive(&req.ops);
    let ops = s.store.ops_since(&req.vv);
    if accepted > 0 || !ops.is_empty() {
        println!("sync: accepted {accepted}, returning {}", ops.len());
    }
    Json(SyncResponse { vv: s.store.version_vector(), ops })
}
