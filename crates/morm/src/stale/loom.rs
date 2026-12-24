//! T-0318's `loom` case: every interleaving of the machine's own lock-free
//! words, under the orderings Rust's memory model allows, which real threads
//! on x86-64 never show. Run as
//! `RUSTFLAGS="--cfg morm_loom" cargo test --locked -p morm --lib stale::loom`.
//!
//! One thread writes as steps do: the marker and then the raised statement
//! generation, a window's end and then the due bits, and a pending slot,
//! its bytes cleared by `end_confirm` or the slot reused for another text.
//! The others read as runs and checkouts do. With [`Strict`], the machine's
//! orderings, every check holds; with [`Weak`], the generation word relaxed
//! and the sequence locks' fence after the odd store dropped, `loom` finds
//! an interleaving that breaks each.

use std::sync::Arc;

use loom::thread;

use super::atomics::{Orders, SeqLock, Strict, Weak, WindowEnd, Word, word};

/// Every interleaving with up to three preemptions, `loom`'s usual bound,
/// which keeps a model of three threads to seconds.
fn model(f: impl Fn() + Sync + Send + 'static) {
    let mut builder = loom::model::Builder::new();
    builder.preemption_bound = Some(3);
    builder.check(f);
}

/// A thread that reads the raised generation reads that marker or a newer
/// one, whole.
fn marker_then_generation<O: Orders>() {
    model(|| {
        let state = Arc::new((Word::<O>::new(), SeqLock::<2, O>::new([1, 0])));
        let step = {
            let state = Arc::clone(&state);
            thread::spawn(move || {
                state.1.write([1, 0xabcd]);
                let w = state.0.load();
                state.0.swap(w, word::raise_stmt(w)).unwrap();
            })
        };
        let w = state.0.load();
        let marker = state.1.read();
        if word::stmt(w) == 1 {
            assert_eq!(marker, [1, 0xabcd], "the raised generation's marker");
        } else {
            assert!(marker == [1, 0] || marker == [1, 0xabcd], "{marker:?}");
        }
        step.join().unwrap();
    });
}

/// A prepare reading the marker while a step changes it gets a marker some
/// step wrote, never half of one.
fn marker_whole<O: Orders>() {
    model(|| {
        let marker = Arc::new(SeqLock::<2, O>::new([1, 0]));
        let step = {
            let marker = Arc::clone(&marker);
            thread::spawn(move || marker.write([2, 7]))
        };
        let m = marker.read();
        assert!(m == [1, 0] || m == [2, 7], "torn: {m:?}");
        step.join().unwrap();
    });
}

/// A pending lookup racing `end_confirm`, or the slot's reuse for another
/// text, gets the slot as some step left it.
fn slot_whole<O: Orders>() {
    model(|| {
        let slot = Arc::new(SeqLock::<3, O>::new([42, 7, 0]));
        let step = {
            let slot = Arc::clone(&slot);
            thread::spawn(move || {
                slot.write([42, 0, 0]);
                slot.write([43, 9, 1]);
            })
        };
        let s = slot.read();
        assert!(
            s == [42, 7, 0] || s == [42, 0, 0] || s == [43, 9, 1],
            "one text's key with another state's: {s:?}"
        );
        step.join().unwrap();
    });
}

/// A checkout that reads due bits reads the window's end they wait for, and
/// at most one checkout wins the take.
fn window_then_due<O: Orders>() {
    model(|| {
        let state = Arc::new((Word::<O>::new(), WindowEnd::<O>::new()));
        state.1.store(5);
        let step = {
            let state = Arc::clone(&state);
            thread::spawn(move || {
                state.1.store(10);
                let w = state.0.load();
                state.0.swap(w, word::with_due(w, 1)).unwrap();
            })
        };
        let checkouts: Vec<_> = (0..2)
            .map(|_| {
                let state = Arc::clone(&state);
                thread::spawn(move || {
                    let w = state.0.load();
                    if word::due(w) != 0 && !word::starting(w) {
                        assert_eq!(state.1.load(), 10, "the window the due bits wait for");
                        return state.0.swap(w, w | word::STARTING).is_ok();
                    }
                    false
                })
            })
            .collect();
        let won = checkouts
            .into_iter()
            .map(|c| c.join().unwrap())
            .filter(|w| *w)
            .count();
        assert!(won <= 1, "{won} checkouts took it");
        step.join().unwrap();
    });
}

fn breaks(f: fn()) -> bool {
    std::panic::catch_unwind(f).is_err()
}

// covers: R-1270, T-0318
#[test]
fn every_interleaving_keeps_the_words_whole_and_ordered() {
    marker_then_generation::<Strict>();
    marker_whole::<Strict>();
    slot_whole::<Strict>();
    window_then_due::<Strict>();
}

// covers: R-1270, T-0318
#[test]
fn weaker_orderings_break_each_of_them() {
    assert!(
        breaks(marker_then_generation::<Weak>),
        "the generation word relaxed"
    );
    assert!(
        breaks(window_then_due::<Weak>),
        "the generation word relaxed"
    );
    assert!(
        breaks(marker_whole::<Weak>),
        "the fence after the odd store dropped"
    );
    assert!(
        breaks(slot_whole::<Weak>),
        "the fence after the odd store dropped"
    );
}
