use kioku_core::{NoteId, Op, ReplicaId, Store, SyncRequest, SyncResponse};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::{exit, Command};

const DEFAULT_SERVER: &str = "http://localhost:8765";

#[derive(Serialize, Deserialize)]
struct Config {
    replica: ReplicaId,
    server: String,
    /// Server version vector as of the last sync, so we only push new ops.
    #[serde(default)]
    server_vv: BTreeMap<ReplicaId, u64>,
}

struct App {
    config: Config,
    config_path: PathBuf,
    oplog_path: PathBuf,
    store: Store,
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").expect("HOME not set"))
}

impl App {
    fn open() -> App {
        let config_dir = std::env::var("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| home().join(".config"))
            .join("kioku");
        let data_dir = std::env::var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| home().join(".local/share"))
            .join("kioku");
        fs::create_dir_all(&config_dir).expect("create config dir");
        fs::create_dir_all(&data_dir).expect("create data dir");

        let config_path = config_dir.join("config.json");
        let config: Config = match fs::read_to_string(&config_path) {
            Ok(s) => serde_json::from_str(&s).expect("config.json is corrupt"),
            Err(_) => {
                let c = Config {
                    // Random nonzero id; 0 is reserved for the server.
                    replica: rand::random::<u32>().max(1),
                    server: DEFAULT_SERVER.to_string(),
                    server_vv: BTreeMap::new(),
                };
                fs::write(&config_path, serde_json::to_string_pretty(&c).unwrap())
                    .expect("write config");
                c
            }
        };

        let oplog_path = data_dir.join("oplog.jsonl");
        let ops: Vec<Op> = match fs::read_to_string(&oplog_path) {
            Ok(s) => s
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| serde_json::from_str(l).expect("oplog line is corrupt"))
                .collect(),
            Err(_) => Vec::new(),
        };
        let store = Store::load(config.replica, ops);
        App { config, config_path, oplog_path, store }
    }

    fn save(&self) {
        let mut out = String::new();
        for op in self.store.all_ops() {
            out.push_str(&serde_json::to_string(op).unwrap());
            out.push('\n');
        }
        let tmp = self.oplog_path.with_extension("jsonl.tmp");
        fs::write(&tmp, out).expect("write oplog");
        fs::rename(&tmp, &self.oplog_path).expect("replace oplog");
        fs::write(
            &self.config_path,
            serde_json::to_string_pretty(&self.config).unwrap(),
        )
        .expect("write config");
    }

    /// Resolve a note by unique id prefix.
    fn resolve(&self, prefix: &str) -> NoteId {
        let matches: Vec<NoteId> = self
            .store
            .note_ids()
            .into_iter()
            .filter(|id| id.starts_with(prefix))
            .collect();
        match matches.len() {
            0 => {
                eprintln!("kioku: no note matches '{prefix}'");
                exit(1);
            }
            1 => matches.into_iter().next().unwrap(),
            _ => {
                eprintln!("kioku: '{prefix}' is ambiguous: {}", matches.join(", "));
                exit(1);
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");

    let mut app = App::open();
    match cmd {
        "new" => {
            let title = args.get(1).map(String::as_str).unwrap_or("");
            let body = match args.iter().position(|a| a == "-m") {
                Some(i) => args.get(i + 1).cloned().unwrap_or_default(),
                None => String::new(),
            };
            let (id, _) = app.store.create_note(title);
            if !body.is_empty() {
                app.store.set_text(&id, &body);
            }
            app.save();
            println!("{id}");
        }
        "list" | "ls" => {
            for s in app.store.summaries() {
                let first_line = s.text.lines().next().unwrap_or("");
                println!("{:<14} {:<24} {}", s.id, s.title, first_line);
            }
        }
        "cat" => {
            let id = app.resolve(args.get(1).map(String::as_str).unwrap_or(""));
            let text = app.store.text(&id).unwrap();
            print!("{text}");
            if !text.ends_with('\n') {
                println!();
            }
        }
        "edit" => {
            let id = app.resolve(args.get(1).map(String::as_str).unwrap_or(""));
            let current = app.store.text(&id).unwrap();
            let tmp = std::env::temp_dir()
                .join(format!("kioku-{}-{}.md", std::process::id(), id));
            fs::write(&tmp, &current).expect("write temp file");
            let editor = std::env::var("EDITOR").unwrap_or_else(|_| "vi".into());
            // Run through the shell so EDITOR may contain arguments.
            let status = Command::new("sh")
                .arg("-c")
                .arg(format!("{editor} \"$0\""))
                .arg(&tmp)
                .status()
                .unwrap_or_else(|e| {
                    eprintln!("kioku: failed to launch {editor}: {e}");
                    exit(1);
                });
            if !status.success() {
                eprintln!("kioku: editor exited nonzero, discarding");
                let _ = fs::remove_file(&tmp);
                exit(1);
            }
            let edited = fs::read_to_string(&tmp).expect("read temp file");
            let _ = fs::remove_file(&tmp);
            if edited == current {
                println!("no changes");
            } else {
                let ops = app.store.set_text(&id, &edited);
                app.save();
                println!("saved ({} ops)", ops.len());
            }
        }
        "title" => {
            let id = app.resolve(args.get(1).map(String::as_str).unwrap_or(""));
            let title = args.get(2).cloned().unwrap_or_default();
            app.store.set_title(&id, &title);
            app.save();
        }
        "rm" => {
            let id = app.resolve(args.get(1).map(String::as_str).unwrap_or(""));
            app.store.delete_note(&id);
            app.save();
            println!("deleted {id}");
        }
        "sync" => {
            if let Some(i) = args.iter().position(|a| a == "--server") {
                if let Some(url) = args.get(i + 1) {
                    app.config.server = url.clone();
                }
            }
            let req = SyncRequest {
                vv: app.store.version_vector(),
                ops: app.store.ops_since(&app.config.server_vv),
            };
            let pushed = req.ops.len();
            let url = format!("{}/api/sync", app.config.server);
            let resp: SyncResponse = match ureq::post(&url).send_json(&req) {
                Ok(r) => r.into_json().expect("malformed server response"),
                Err(e) => {
                    eprintln!("kioku: sync with {url} failed: {e}");
                    exit(1);
                }
            };
            let pulled = app.store.receive(&resp.ops);
            app.config.server_vv = resp.vv;
            app.save();
            println!("synced: pushed {pushed} ops, pulled {pulled} ops");
        }
        "status" => {
            println!("replica:  {}", app.config.replica);
            println!("server:   {}", app.config.server);
            println!("notes:    {}", app.store.note_ids().len());
            println!("ops:      {}", app.store.all_ops().len());
        }
        _ => {
            eprintln!(
                "kioku — CRDT-synced memo

usage:
  kioku new <title> [-m <body>]   create a note, prints its id
  kioku list                      list notes
  kioku cat <id>                  print note body
  kioku edit <id>                 edit note in $EDITOR
  kioku title <id> <title>        rename note
  kioku rm <id>                   delete note
  kioku sync [--server <url>]     sync with server (default {DEFAULT_SERVER})
  kioku status                    show replica info

<id> may be any unique prefix of a note id."
            );
        }
    }
}
