mod diff;
mod doc;
mod op;
mod store;
mod sync;

pub use op::{NoteId, Op, OpId, OpKind, ReplicaId};
pub use store::{NoteSummary, Store};
pub use sync::{SyncRequest, SyncResponse};

#[cfg(test)]
mod tests {
    use super::*;

    fn type_text(store: &mut Store, note: &NoteId, text: &str) -> Vec<Op> {
        let mut ops = Vec::new();
        for (i, ch) in text.chars().enumerate() {
            ops.push(store.insert_at(note, i, ch));
        }
        ops
    }

    #[test]
    fn typing_reads_back() {
        let mut a = Store::new(1);
        let (note, _) = a.create_note("memo");
        type_text(&mut a, &note, "hello");
        assert_eq!(a.text(&note).unwrap(), "hello");
        assert_eq!(a.title(&note).unwrap(), "memo");
    }

    #[test]
    fn concurrent_head_inserts_converge_without_interleaving() {
        let mut a = Store::new(1);
        let (note, create_ops) = a.create_note("");
        let mut b = Store::new(2);
        b.receive(&create_ops);

        let ops_a = type_text(&mut a, &note, "aa");
        let ops_b = type_text(&mut b, &note, "bb");

        a.receive(&ops_b);
        b.receive(&ops_a);

        assert_eq!(a.text(&note).unwrap(), b.text(&note).unwrap());
        let text = a.text(&note).unwrap();
        assert!(text == "aabb" || text == "bbaa", "no interleave, got {text}");
    }

    #[test]
    fn out_of_order_delivery_is_buffered() {
        let mut a = Store::new(1);
        let (note, create_ops) = a.create_note("");
        let ops = type_text(&mut a, &note, "hi");

        let mut b = Store::new(2);
        // Deliver in reverse: inserts arrive before the note exists.
        let mut reversed: Vec<Op> = create_ops.clone();
        reversed = ops.iter().rev().chain(reversed.iter().rev()).cloned().collect();
        b.receive(&reversed);

        assert_eq!(b.text(&note).unwrap(), "hi");
        assert_eq!(b.pending_count(), 0);
    }

    #[test]
    fn lww_title_conflict_picks_one_winner() {
        let mut a = Store::new(1);
        let (note, create_ops) = a.create_note("orig");
        let mut b = Store::new(2);
        b.receive(&create_ops);

        let op_a = a.set_title(&note, "from-a");
        let op_b = b.set_title(&note, "from-b");

        a.receive(&[op_b.clone()]);
        b.receive(&[op_a.clone()]);

        assert_eq!(a.title(&note), b.title(&note));
        // Equal lamport -> higher replica id wins.
        assert_eq!(a.title(&note).unwrap(), "from-b");
    }

    #[test]
    fn set_text_applies_diff() {
        let mut a = Store::new(1);
        let (note, _) = a.create_note("");
        a.set_text(&note, "hello world");
        assert_eq!(a.text(&note).unwrap(), "hello world");
        a.set_text(&note, "hello brave world");
        assert_eq!(a.text(&note).unwrap(), "hello brave world");
        a.set_text(&note, "hello");
        assert_eq!(a.text(&note).unwrap(), "hello");
    }

    #[test]
    fn delete_note_tombstones() {
        let mut a = Store::new(1);
        let (note, _) = a.create_note("bye");
        a.delete_note(&note);
        assert!(!a.contains(&note));
        assert!(a.note_ids().is_empty());
    }

    #[test]
    fn sync_roundtrip_via_ops_since() {
        let mut a = Store::new(1);
        let mut b = Store::new(2);
        let (note, _) = a.create_note("shared");
        a.set_text(&note, "from a");

        // b pulls everything it lacks.
        b.receive(&a.ops_since(&b.version_vector()));
        assert_eq!(b.text(&note).unwrap(), "from a");

        // Offline edits on both sides, then exchange.
        a.set_text(&note, "from a, edited");
        b.set_text(&note, "from a too");
        let for_b = a.ops_since(&b.version_vector());
        let for_a = b.ops_since(&a.version_vector());
        a.receive(&for_a);
        b.receive(&for_b);

        assert_eq!(a.text(&note), b.text(&note));
    }

    #[test]
    fn load_replays_log_and_continues_numbering() {
        let mut a = Store::new(1);
        let (note, _) = a.create_note("persist");
        a.set_text(&note, "saved");
        let log: Vec<Op> = a.all_ops().to_vec();

        let mut a2 = Store::load(1, log);
        assert_eq!(a2.text(&note).unwrap(), "saved");

        // New ops must not collide with replayed ones.
        let op = a2.set_text(&note, "saved more").remove(0);
        assert!(a2.all_ops().iter().filter(|o| o.id == op.id).count() == 1);
    }
}
