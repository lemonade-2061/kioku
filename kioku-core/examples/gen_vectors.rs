//! Generates JSON conformance vectors for non-Rust ports of the CRDT.
//! Each case is a list of ops in a specific delivery order plus the
//! exact state a fresh replica must reach after applying them.
//!
//! Usage: cargo run -p kioku-core --example gen_vectors -- <out.json>

use kioku_core::{Op, Store};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use serde::Serialize;

#[derive(Serialize)]
struct Vectors {
    cases: Vec<Case>,
}

#[derive(Serialize)]
struct Case {
    name: String,
    ops: Vec<Op>,
    expected: Vec<ExpectedNote>,
}

#[derive(Serialize)]
struct ExpectedNote {
    id: String,
    title: String,
    text: String,
}

fn expected_of(store: &Store) -> Vec<ExpectedNote> {
    store
        .summaries()
        .into_iter()
        .map(|s| ExpectedNote { id: s.id, title: s.title, text: s.text })
        .collect()
}

fn case(name: &str, ops: Vec<Op>) -> Case {
    // Ground truth: replay on a fresh replica using the Rust impl.
    let mut verifier = Store::new(0xFFFF);
    verifier.receive(&ops);
    assert_eq!(verifier.pending_count(), 0, "case {name} has stuck ops");
    Case { name: name.to_string(), ops, expected: expected_of(&verifier) }
}

fn main() {
    let out_path = std::env::args().nth(1).expect("usage: gen_vectors <out.json>");
    let mut cases = Vec::new();

    // 1. Plain typing.
    {
        let mut a = Store::new(1);
        let (note, _) = a.create_note("hello note");
        a.set_text(&note, "hello world");
        cases.push(case("basic_typing", a.all_ops().to_vec()));
    }

    // 2. Concurrent inserts at the head must not interleave.
    {
        let mut a = Store::new(1);
        let (note, create_ops) = a.create_note("conflict");
        let mut b = Store::new(2);
        b.receive(&create_ops);
        a.set_text(&note, "aaa");
        b.set_text(&note, "bbb");
        let from_b = b.ops_since(&a.version_vector());
        a.receive(&from_b);
        cases.push(case("concurrent_head_inserts", a.all_ops().to_vec()));
    }

    // 3. Reverse delivery: every op arrives before its dependencies.
    {
        let mut a = Store::new(1);
        let (note, _) = a.create_note("reversed");
        a.set_text(&note, "abc");
        let mut ops: Vec<Op> = a.all_ops().to_vec();
        ops.reverse();
        cases.push(case("reverse_delivery", ops));
    }

    // 4. LWW title conflict: same lamport, higher replica wins.
    {
        let mut a = Store::new(1);
        let (note, create_ops) = a.create_note("");
        let mut b = Store::new(2);
        b.receive(&create_ops);
        let ta = a.set_title(&note, "title from a");
        let tb = b.set_title(&note, "title from b");
        let mut ops = create_ops;
        ops.push(ta);
        ops.push(tb);
        cases.push(case("lww_title", ops));
    }

    // 5. Deletes, including a deleted note.
    {
        let mut a = Store::new(1);
        let (keep, _) = a.create_note("keeper");
        a.set_text(&keep, "kept text");
        a.set_text(&keep, "kept");
        let (gone, _) = a.create_note("doomed");
        a.set_text(&gone, "bye");
        a.delete_note(&gone);
        cases.push(case("deletes_and_tombstones", a.all_ops().to_vec()));
    }

    // 6. Seeded fuzz rounds, delivered shuffled.
    for seed in 0..5u64 {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut stores = vec![Store::new(1), Store::new(2), Store::new(3)];
        let (note, create_ops) = stores[0].create_note("fuzz");
        stores[1].receive(&create_ops);
        stores[2].receive(&create_ops);
        for _ in 0..120 {
            let i = rng.gen_range(0..stores.len());
            match rng.gen_range(0..8) {
                0..=4 => {
                    let len = stores[i].text(&note).map_or(0, |t| t.chars().count());
                    if len > 0 && rng.gen_bool(0.4) {
                        let pos = rng.gen_range(0..len);
                        stores[i].delete_at(&note, pos);
                    } else {
                        let pos = rng.gen_range(0..=len);
                        let ch = (b'a' + rng.gen_range(0..26)) as char;
                        stores[i].insert_at(&note, pos, ch);
                    }
                }
                5 => {
                    let title = format!("t{}", rng.gen_range(0..100));
                    stores[i].set_title(&note, &title);
                }
                _ => {
                    let j = rng.gen_range(0..stores.len());
                    if i != j {
                        let vv = stores[j].version_vector();
                        let ops = stores[i].ops_since(&vv);
                        stores[j].receive(&ops);
                    }
                }
            }
        }
        // Collect the union of all ops and shuffle the delivery order.
        let mut all: Vec<Op> = Vec::new();
        let empty = std::collections::BTreeMap::new();
        for s in &stores {
            for op in s.ops_since(&empty) {
                if !all.iter().any(|o: &Op| o.id == op.id) {
                    all.push(op);
                }
            }
        }
        all.shuffle(&mut rng);
        cases.push(case(&format!("fuzz_shuffled_{seed}"), all));
    }

    let json = serde_json::to_string_pretty(&Vectors { cases }).unwrap();
    std::fs::write(&out_path, json).unwrap();
    eprintln!("wrote {out_path}");
}
