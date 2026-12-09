//! Group masks: which groups a query runs with (proof 3).

use std::fmt;
use std::marker::PhantomData;

use crate::model::Model;

/// A mask of `N * 64` group bits. `morm::groups!` counts its groups, the
/// built-in `sudo` at bit 0 included, picks `N = ceil(count / 64)`, and emits
/// its mask as its own newtype over `Bits<N>`, so a group from another
/// `groups!` is a type error.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Bits<const N: usize>([u64; N]);

/// What generic code needs from a mask of any size. Implemented for every
/// [`Bits`]`<N>` and for `()`, the mask of a model with no groups of that
/// kind, which is 0 bytes.
pub trait MaskBits: Copy + Send + Sync + 'static {
    /// The mask with no bit set.
    const EMPTY: Self;
    /// Sets bit `bit`.
    fn set(&mut self, bit: u16);
    /// Whether bit `bit` is set.
    fn has(&self, bit: u16) -> bool;
}

impl<const N: usize> MaskBits for Bits<N> {
    const EMPTY: Self = Bits([0; N]);

    fn set(&mut self, bit: u16) {
        self.0[usize::from(bit / 64)] |= 1 << (bit % 64);
    }

    fn has(&self, bit: u16) -> bool {
        self.0
            .get(usize::from(bit / 64))
            .is_some_and(|w| w & (1 << (bit % 64)) != 0)
    }
}

impl MaskBits for () {
    const EMPTY: Self = ();

    fn set(&mut self, bit: u16) {
        panic!("group bit {bit} set on a model with no groups of this kind");
    }

    fn has(&self, _bit: u16) -> bool {
        false
    }
}

/// The groups a query on model `M` runs with: the app's global groups and
/// `M`'s own scoped groups. A `Mask<Order>` where a `Mask<Product>` is
/// expected is a type error.
pub struct Mask<M: Model> {
    global: M::Global,
    scoped: M::Scoped,
}

impl<M: Model> Mask<M> {
    /// The mask with no group in it.
    pub const EMPTY: Self = Mask {
        global: M::Global::EMPTY,
        scoped: M::Scoped::EMPTY,
    };

    /// The global groups.
    pub fn global(&self) -> &M::Global {
        &self.global
    }

    /// The model's scoped groups.
    pub fn scoped(&self) -> &M::Scoped {
        &self.scoped
    }
}

impl<M: Model> Clone for Mask<M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M: Model> Copy for Mask<M> {}

impl<M: Model> fmt::Debug for Mask<M>
where
    M::Global: fmt::Debug,
    M::Scoped: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Mask")
            .field("global", &self.global)
            .field("scoped", &self.scoped)
            .finish()
    }
}

/// Implemented by the `G` that `morm::groups!` emits:
/// `impl GlobalGroups for G { type Mask = Mask; }`. `#[model]` fills
/// `Model::Global` from the `G` in scope as `<G as GlobalGroups>::Mask`.
pub trait GlobalGroups {
    /// The app's global mask.
    type Mask: MaskBits;
}

/// One global group: a bit of mask `K`. `groups!` emits one per group as a
/// field of `G`, so `G.admin` names the group.
pub struct GlobalGroup<K> {
    bit: u16,
    mask: PhantomData<fn() -> K>,
}

impl<K: MaskBits> GlobalGroup<K> {
    /// The group at `bit`, as `groups!` writes it.
    #[doc(hidden)]
    pub const fn new(bit: u16) -> Self {
        GlobalGroup {
            bit,
            mask: PhantomData,
        }
    }

    /// The group's bit.
    pub const fn bit(self) -> u16 {
        self.bit
    }
}

impl<K> Clone for GlobalGroup<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for GlobalGroup<K> {}

impl<K> fmt::Debug for GlobalGroup<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("GlobalGroup").field(&self.bit).finish()
    }
}

/// What `db.groups(mask)` takes: a [`Mask`]`<M>`, which holds scoped groups
/// and works on `M` only; the app's global mask, which `groups!` emits with
/// `impl GroupMask for Mask {}` and which works on every model; or one global
/// group, as in `db.groups(G.sudo)`.
pub trait GroupMask: Copy + Send + Sync + 'static {}

impl<M: Model> GroupMask for Mask<M> {}

impl<K: MaskBits> GroupMask for GlobalGroup<K> {}

/// Every group, as `db.sudo()` passes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sudo;

impl GroupMask for Sudo {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_set_and_read_across_words() {
        let mut m = Bits::<2>::EMPTY;
        for bit in [0, 63, 64, 127] {
            assert!(!m.has(bit));
            m.set(bit);
            assert!(m.has(bit));
        }
        assert!(!m.has(1));
        assert!(!m.has(128), "a bit past the mask is never set");
        assert_eq!(size_of::<Bits<1>>(), 8);
        assert_eq!(size_of::<Bits<2>>(), 16);
        assert_eq!(size_of::<()>(), 0);
    }

    #[test]
    fn the_unit_mask_has_no_bit() {
        assert!(!().has(0));
    }

    #[test]
    #[should_panic(expected = "no groups of this kind")]
    fn the_unit_mask_refuses_a_bit() {
        MaskBits::set(&mut (), 3);
    }
}
