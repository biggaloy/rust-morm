//! The machine's lock-free words (R-1270): the generation word, the marker's
//! sequence lock, a pending slot's sequence lock and the window's end. Their
//! atomics come through a shim, `loom`'s under `cfg(morm_loom)` and the
//! standard library's otherwise, so the `loom` test checks these very
//! functions under every interleaving Rust's memory model allows.
//!
//! Each type takes its orderings from an [`Orders`]: the machine uses
//! [`Strict`], and the `loom` test also runs two weaker ones, the generation
//! word's reads and compare-and-swaps relaxed, and the sequence locks'
//! release fence after the odd store dropped, to show `loom` finds the break
//! each would cause. A checkout's lock-free part and the pending check are
//! functions here too, [`checkout_swap`] and [`pending_check`], which the
//! machine and the `loom` model both call.

#[cfg(morm_loom)]
pub(crate) use loom::sync::atomic::{AtomicU64, Ordering, fence};
#[cfg(not(morm_loom))]
pub(crate) use std::sync::atomic::{AtomicU64, Ordering, fence};

/// The orderings the words use.
pub(crate) trait Orders: Send + Sync + 'static {
    /// A read of the generation word, or of the window's end, with no lock.
    const WORD_LOAD: Ordering;
    /// A compare-and-swap on the generation word, its success.
    const WORD_CAS: Ordering;
    /// A store of the window's end.
    const WINDOW_STORE: Ordering;
    /// Whether a sequence lock's writer fences after making the sequence odd.
    const FENCE_AFTER_ODD: bool;
}

/// What the machine uses: acquire reads and acquire-release swaps.
pub(crate) struct Strict;

impl Orders for Strict {
    const WORD_LOAD: Ordering = Ordering::Acquire;
    const WORD_CAS: Ordering = Ordering::AcqRel;
    const WINDOW_STORE: Ordering = Ordering::Release;
    const FENCE_AFTER_ODD: bool = true;
}

/// The generation word's fields, packed into one `u64`.
pub(crate) mod word {
    /// The statement generation: bits 0 to 20.
    pub(crate) const STMT_BITS: u32 = 21;
    const STMT_MASK: u64 = (1 << STMT_BITS) - 1;
    /// The connection generation: bits 21 to 41.
    const CONN_SHIFT: u32 = 21;
    const CONN_MASK: u64 = ((1 << 21) - 1) << CONN_SHIFT;
    /// The due action: bits 42 and 43.
    const DUE_SHIFT: u32 = 42;
    const DUE_MASK: u64 = 0b11 << DUE_SHIFT;
    /// The starting bit: bit 44.
    pub(crate) const STARTING: u64 = 1 << 44;
    /// The pending entry count: bits 45 to 57, up to 8191.
    const COUNT_SHIFT: u32 = 45;
    const COUNT_MASK: u64 = ((1 << 13) - 1) << COUNT_SHIFT;

    pub(crate) const fn stmt(w: u64) -> u32 {
        (w & STMT_MASK) as u32
    }
    pub(crate) const fn conn(w: u64) -> u32 {
        ((w & CONN_MASK) >> CONN_SHIFT) as u32
    }
    /// 0 none, 1 clear, 2 salt, 3 replace.
    pub(crate) const fn due(w: u64) -> u8 {
        ((w & DUE_MASK) >> DUE_SHIFT) as u8
    }
    pub(crate) const fn starting(w: u64) -> bool {
        w & STARTING != 0
    }
    pub(crate) const fn count(w: u64) -> u32 {
        ((w & COUNT_MASK) >> COUNT_SHIFT) as u32
    }
    pub(crate) const fn raise_stmt(w: u64) -> u64 {
        (w & !STMT_MASK) | ((w + 1) & STMT_MASK)
    }
    pub(crate) const fn raise_conn(w: u64) -> u64 {
        (w & !CONN_MASK) | ((w + (1 << CONN_SHIFT)) & CONN_MASK)
    }
    pub(crate) const fn with_due(w: u64, due: u8) -> u64 {
        (w & !DUE_MASK) | ((due as u64) << DUE_SHIFT)
    }
    pub(crate) const fn with_count(w: u64, count: u32) -> u64 {
        (w & !COUNT_MASK) | ((count as u64) << COUNT_SHIFT)
    }
}

/// The generation word (R-1270's state table).
pub(crate) struct Word<O: Orders = Strict> {
    w: AtomicU64,
    orders: std::marker::PhantomData<O>,
}

impl<O: Orders> Word<O> {
    pub(crate) fn new() -> Self {
        Word {
            w: AtomicU64::new(0),
            orders: std::marker::PhantomData,
        }
    }

    /// One read with no lock: acquire.
    #[inline]
    pub(crate) fn load(&self) -> u64 {
        self.w.load(O::WORD_LOAD)
    }

    /// One compare-and-swap, acquire-release: `Err` with the word found when
    /// another landed first.
    #[inline]
    pub(crate) fn swap(&self, from: u64, to: u64) -> Result<(), u64> {
        self.w
            .compare_exchange(from, to, O::WORD_CAS, O::WORD_LOAD)
            .map(drop)
    }
}

/// A window's end, as nanoseconds on the machine's clock; 0 is no window.
pub(crate) struct WindowEnd<O: Orders = Strict> {
    end: AtomicU64,
    orders: std::marker::PhantomData<O>,
}

impl<O: Orders> WindowEnd<O> {
    pub(crate) fn new() -> Self {
        WindowEnd {
            end: AtomicU64::new(0),
            orders: std::marker::PhantomData,
        }
    }
    pub(crate) fn store(&self, end: u64) {
        self.end.store(end, O::WINDOW_STORE);
    }
    pub(crate) fn load(&self) -> u64 {
        self.end.load(O::WORD_LOAD)
    }
}

/// A sequence lock over `N` words: steps write it under the stale lock, and
/// readers with no lock get a whole value some step wrote.
pub(crate) struct SeqLock<const N: usize, O: Orders = Strict> {
    seq: AtomicU64,
    words: [AtomicU64; N],
    orders: std::marker::PhantomData<O>,
}

impl<const N: usize, O: Orders> SeqLock<N, O> {
    pub(crate) fn new(words: [u64; N]) -> Self {
        SeqLock {
            seq: AtomicU64::new(0),
            words: words.map(AtomicU64::new),
            orders: std::marker::PhantomData,
        }
    }

    /// Writes the words: the sequence odd, a release fence, the words
    /// relaxed, the sequence even with a release store. Only ever called by
    /// one writer at a time, under the stale lock.
    pub(crate) fn write(&self, words: [u64; N]) {
        let s = self.seq.load(Ordering::Relaxed);
        self.seq.store(s.wrapping_add(1), Ordering::Relaxed);
        if O::FENCE_AFTER_ODD {
            fence(Ordering::Release);
        }
        for (slot, w) in self.words.iter().zip(words) {
            slot.store(w, Ordering::Relaxed);
        }
        self.seq.store(s.wrapping_add(2), Ordering::Release);
    }

    /// Reads the words whole: the sequence with acquire, the words relaxed,
    /// an acquire fence and the sequence again, reading again while it was
    /// odd or changed.
    pub(crate) fn read(&self) -> [u64; N] {
        loop {
            let s1 = self.seq.load(Ordering::Acquire);
            let words = std::array::from_fn(|i| self.words[i].load(Ordering::Relaxed));
            fence(Ordering::Acquire);
            let s2 = self.seq.load(Ordering::Relaxed);
            if s1 == s2 && s1.is_multiple_of(2) {
                return words;
            }
            #[cfg(morm_loom)]
            loom::thread::yield_now();
            #[cfg(not(morm_loom))]
            std::hint::spin_loop();
        }
    }
}

/// A checkout's lock-free part (R-0982, E4): one read of the generation
/// word; while an action is due and the starting bit is clear, one read of
/// the window's end, and once `now` has reached it, one compare-and-swap
/// that sets the starting bit and changes nothing else; `now` is read only
/// then. The word it read, the window's end it read, if it read one, and
/// whether its swap won the take, which the caller then finishes in a step.
/// [`Machine::checkout`] and the `loom` model both run it.
///
/// [`Machine::checkout`]: super::Machine::checkout
pub(crate) fn checkout_swap<O: Orders>(
    word: &Word<O>,
    window_end: &WindowEnd<O>,
    now: impl FnOnce() -> u64,
) -> (u64, Option<u64>, bool) {
    let w = word.load();
    if word::due(w) == 0 || word::starting(w) {
        return (w, None, false);
    }
    let end = window_end.load();
    let won = now() >= end && word.swap(w, w | word::STARTING).is_ok();
    (w, Some(end), won)
}

/// The pending check before a cached run, with its lookup (R-1270): one read
/// of the generation word, and while its entry count isn't zero, a scan of
/// the slots for `text`, each slot read whole. The word it read, and the
/// slot holding `text`, as a step left it. [`Machine::before_run`] and the
/// `loom` model both run it.
///
/// [`Machine::before_run`]: super::Machine::before_run
pub(crate) fn pending_check<O: Orders>(
    word: &Word<O>,
    slots: &[SeqLock<3, O>],
    text: u64,
) -> (u64, Option<[u64; 3]>) {
    let w = word.load();
    if word::count(w) == 0 {
        return (w, None);
    }
    let found = slots.iter().find_map(|s| {
        let words = s.read();
        (words[0] == text).then_some(words)
    });
    (w, found)
}
