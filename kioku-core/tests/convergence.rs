use kioku_core::{NoteId, Store};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

/// Fuzz-style convergence check: three replicas make random edits and
/// sync pairwise in random order; after a final full exchange they
/// must agree exactly. Seeded so failures reproduce.
#[test]
fn three_replicas_converge_under_random_edits_and_syncs() {
    for seed in 0..20u64 {
        run_round(seed);
    }
}

fn run_round(seed: u64) {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut stores = vec![Store::new(1), Store::new(2), Store::new(3)];

    // Shared starting note everyone knows about.
    let (note, create_ops) = stores[0].create_note("fuzz");
    stores[1].receive(&create_ops);
    stores[2].receive(&create_ops);

    for _ in 0..200 {
        let i = rng.gen_range(0..stores.len());
        match rng.gen_range(0..10) {
            // Most actions are edits on the shared note.
            0..=5 => {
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
            6 => {
                let title = format!("t{}", rng.gen_range(0..100));
                stores[i].set_title(&note, &title);
            }
            7 => {
                // Whole-body replacement via the diff path.
                let n: usize = rng.gen_range(0..8);
                let body: String =
                    (0..n).map(|_| (b'a' + rng.gen_range(0..26)) as char).collect();
                stores[i].set_text(&note, &body);
            }
            // Occasionally a pairwise sync.
            _ => {
                let j = rng.gen_range(0..stores.len());
                if i != j {
                    sync_pair(&mut stores, i, j);
                }
            }
        }
    }

    // Final full mesh until quiescent.
    for _ in 0..3 {
        for i in 0..stores.len() {
            for j in 0..stores.len() {
                if i != j {
                    sync_pair(&mut stores, i, j);
                }
            }
        }
    }

    let texts: Vec<String> =
        stores.iter().map(|s| s.text(&note).unwrap()).collect();
    let titles: Vec<String> =
        stores.iter().map(|s| s.title(&note).unwrap()).collect();
    assert!(
        texts.windows(2).all(|w| w[0] == w[1]),
        "seed {seed}: texts diverged: {texts:?}"
    );
    assert!(
        titles.windows(2).all(|w| w[0] == w[1]),
        "seed {seed}: titles diverged: {titles:?}"
    );
    for s in &stores {
        assert_eq!(s.pending_count(), 0, "seed {seed}: stuck pending ops");
    }
    let _: &NoteId = &note;
}

fn sync_pair(stores: &mut [Store], from: usize, to: usize) {
    let vv = stores[to].version_vector();
    let ops = stores[from].ops_since(&vv);
    stores[to].receive(&ops);
}
