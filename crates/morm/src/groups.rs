//! Group masks: which groups a query runs with (proof 3).

use std::fmt;
use std::marker::PhantomData;
use std::ops::BitOr;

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

impl<const N: usize> Bits<N> {
    /// The mask with each of `bits` set, as `groups!` and `#[model]` write
    /// their constants. A bit past the mask fails the constant's evaluation.
    #[doc(hidden)]
    pub const fn __from_bits(bits: &[u16]) -> Self {
        let mut words = [0u64; N];
        let mut i = 0;
        while i < bits.len() {
            let bit = bits[i] as usize;
            words[bit / 64] |= 1 << (bit % 64);
            i += 1;
        }
        Bits(words)
    }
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

/// What the group checks do with two masks of one type, word by word
/// (R-0282): implemented for every [`Bits`]`<N>`, for `()`, and for the mask
/// `groups!` emits. Not public API.
#[doc(hidden)]
pub trait MaskOps: MaskBits {
    /// Adds `other`'s bits to `self`.
    fn union(&mut self, other: &Self);
    /// Whether the two share a bit: the arrays ANDed word by word.
    fn intersects(&self, other: &Self) -> bool;
}

impl<const N: usize> MaskOps for Bits<N> {
    fn union(&mut self, other: &Self) {
        for (a, b) in self.0.iter_mut().zip(other.0) {
            *a |= b;
        }
    }

    fn intersects(&self, other: &Self) -> bool {
        self.0.iter().zip(other.0).any(|(a, b)| a & b != 0)
    }
}

impl MaskOps for () {
    fn union(&mut self, _other: &Self) {}

    fn intersects(&self, _other: &Self) -> bool {
        false
    }
}

/// A name that isn't a group: what `from_names` returns for a name the mask
/// doesn't know (R-0290). Group numbers change when the list changes, so an
/// app stores names and converts them at run time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownGroup {
    name: String,
    /// The model or view with no groups that the name was converted for,
    /// which knows only `sudo`.
    ungrouped: Option<&'static str>,
}

impl UnknownGroup {
    /// The name that isn't a group.
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl fmt::Display for UnknownGroup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.ungrouped {
            None => write!(f, "unknown group `{}`", self.name),
            Some(owner) => write!(
                f,
                "unknown group `{}` for `{owner}`, which has no groups and so knows only \
                 `sudo`: check a user's stored names with the app's `Mask::from_names`",
                self.name
            ),
        }
    }
}

impl std::error::Error for UnknownGroup {}

/// Builds a mask from group names through `place`, which puts a known name's
/// bit in the mask and returns `None` for an unknown name, the error. Not
/// public API: `groups!`'s `Mask::from_names` and `Mask::<M>::from_names`
/// call it.
#[doc(hidden)]
pub fn mask_from_names<K, I>(
    mut mask: K,
    names: I,
    mut place: impl FnMut(&mut K, &str) -> Option<()>,
) -> Result<K, UnknownGroup>
where
    I: IntoIterator,
    I::Item: AsRef<str>,
{
    for name in names {
        let name = name.as_ref();
        if place(&mut mask, name).is_none() {
            return Err(UnknownGroup {
                name: name.to_owned(),
                ungrouped: None,
            });
        }
    }
    Ok(mask)
}

/// What every `#[model]` and view implements beside `Model`: its group
/// table, and where its group names put their bits. Not public API; step 26
/// checks queries against it.
#[doc(hidden)]
pub trait ModelGroups: Model<Global: MaskOps, Scoped: MaskOps> {
    /// Whether the model names a group of either kind. One that doesn't
    /// knows only `sudo` by name (R-0270), since it needs no `G`.
    const HAS_GROUPS: bool;
    /// The grouped fields, by name, in field order. A field with no groups
    /// has no entry, so it's never checked (R-0287).
    const GROUPED_FIELDS: &'static [&'static str];
    /// Each grouped field's groups as a mask, one entry per field of
    /// `GROUPED_FIELDS`, each the size of a handle's mask (R-0286).
    const GROUPED_MASKS: &'static [Mask<Self>];
    /// The bit of one of the model's scoped groups.
    fn scoped_bit(name: &str) -> Option<u16>;
    /// A global group's bit: `Some(Some(bit))` when the model's `Global`
    /// holds it, `Some(None)` for a global group of the app that the
    /// model's `Global`, `()`, holds no bit for, and `None` for a name that
    /// isn't a global group the model can see. A model with no groups sees
    /// only `sudo`, as `Some(None)`.
    fn global_bit(name: &str) -> Option<Option<u16>>;
}

/// Whether a caller with `mask` may reach `field` of `M` (R-0273): a field
/// with no groups is open to everyone, and a grouped one needs at least one
/// of its groups. Not public API; step 26's checks call it.
#[doc(hidden)]
pub fn field_open<M: ModelGroups>(mask: &Mask<M>, field: &str) -> bool {
    match M::GROUPED_FIELDS.iter().position(|f| *f == field) {
        None => true,
        Some(i) => mask.intersects(&M::GROUPED_MASKS[i]),
    }
}

/// What a model's `Global` takes from a global group of mask `K`: for the
/// app's mask, its own groups, setting their bits; for `()`, the `Global` of
/// a model that names no global group, any app's groups, setting nothing,
/// which grants nothing. `groups!` implements it for its `Mask` and for `()`,
/// so `Mask::<M>::with(G.staff)` agrees with `from_names(["staff"])` on a
/// model with only scoped groups. Not public API.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "`{K}` is another `morm::groups!`'s mask, not this model's global groups",
    label = "a group of another `morm::groups!`",
    note = "use the `G` of the `morm::groups!` this model's groups come from"
)]
pub trait TakesGlobal<K> {
    /// Adds `global`'s groups.
    fn take(&mut self, global: &K);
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

    /// The mask with no group in it: add groups with [`Mask::with`].
    pub const fn new() -> Self {
        Self::EMPTY
    }

    /// The mask holding `global` and `scoped`, as `#[model]` writes its
    /// constants.
    #[doc(hidden)]
    pub const fn __from_parts(global: M::Global, scoped: M::Scoped) -> Self {
        Mask { global, scoped }
    }

    /// The mask with the app's global mask `global` added: its bits on a
    /// model whose `Global` is the app's mask, none on one whose `Global` is
    /// `()`. Not public API: `groups!`'s `Mask | Mask<M>` calls it.
    #[doc(hidden)]
    #[must_use]
    pub fn __with_global<K>(mut self, global: &K) -> Self
    where
        M::Global: TakesGlobal<K>,
    {
        self.global.take(global);
        self
    }

    /// The global groups.
    pub fn global(&self) -> &M::Global {
        &self.global
    }

    /// The model's scoped groups.
    pub fn scoped(&self) -> &M::Scoped {
        &self.scoped
    }
}

impl<M: ModelGroups> Mask<M> {
    /// The mask with `group` added: a global group, `G.admin`, or another
    /// mask of the same model, such as one of its scoped groups,
    /// `User::G.billing`. On a model that names no global group, a global
    /// group is taken and sets nothing. On one with scoped groups,
    /// `from_names` takes its name too; on one with no groups, `from_names`
    /// takes only `sudo`.
    #[must_use]
    pub fn with(mut self, group: impl Into<Self>) -> Self {
        let other = group.into();
        self.global.union(&other.global);
        self.scoped.union(&other.scoped);
        self
    }

    /// Whether `self` and `other` share a group: each kind's words ANDed.
    pub fn intersects(&self, other: &Self) -> bool {
        self.global.intersects(&other.global) || self.scoped.intersects(&other.scoped)
    }

    /// The mask holding the groups `names` names, each one of the model's
    /// scoped groups or a global group (R-0290). Group numbers change when
    /// a list changes, so store names, never masks, and convert them here.
    /// A name that's neither is an error. A global group the model holds no
    /// bit for (its `Global` is `()`) sets none. `sudo` works on every
    /// model (R-0270); a model with no groups needs no `G`, so it knows no
    /// other name, and its error says to check names with the app's
    /// `Mask::from_names`.
    pub fn from_names<I>(names: I) -> Result<Self, UnknownGroup>
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        mask_from_names(Self::EMPTY, names, |mask, name| {
            if let Some(bit) = M::scoped_bit(name) {
                mask.scoped.set(bit);
                return Some(());
            }
            if let Some(bit) = M::global_bit(name)? {
                mask.global.set(bit);
            }
            Some(())
        })
        .map_err(|mut e| {
            if !M::HAS_GROUPS {
                e.ungrouped = Some(std::any::type_name::<M>());
            }
            e
        })
    }
}

impl<M: Model> Default for Mask<M> {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl<M: Model, K: MaskBits> From<GlobalGroup<K>> for Mask<M>
where
    M::Global: TakesGlobal<K>,
{
    fn from(group: GlobalGroup<K>) -> Self {
        let mut global = K::EMPTY;
        global.set(group.bit);
        let mut mask = Self::EMPTY;
        mask.global.take(&global);
        mask
    }
}

/// `User::G.billing | G.staff`: the mask with both, as [`Mask::with`].
impl<M: ModelGroups, T: Into<Mask<M>>> BitOr<T> for Mask<M> {
    type Output = Mask<M>;

    fn bitor(self, group: T) -> Mask<M> {
        self.with(group)
    }
}

impl<M: Model> PartialEq for Mask<M>
where
    M::Global: PartialEq,
    M::Scoped: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.global == other.global && self.scoped == other.scoped
    }
}

impl<M: Model> Eq for Mask<M>
where
    M::Global: Eq,
    M::Scoped: Eq,
{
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

/// `G.admin | G.staff`: the app's mask holding both.
impl<K: MaskBits> BitOr for GlobalGroup<K> {
    type Output = K;

    fn bitor(self, other: Self) -> K {
        let mut mask = K::EMPTY;
        mask.set(self.bit);
        mask.set(other.bit);
        mask
    }
}

/// `G.staff | User::G.billing`: a model's mask with the global group added,
/// as [`Mask::with`].
impl<K: MaskBits, M: ModelGroups> BitOr<Mask<M>> for GlobalGroup<K>
where
    M::Global: TakesGlobal<K>,
{
    type Output = Mask<M>;

    fn bitor(self, mask: Mask<M>) -> Mask<M> {
        mask.with(self)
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

/// The type of each inherent constant `G::<name>` that `groups!` emits beside
/// `G`'s field of that name, so `#[model]` finds out at compile time that a
/// scoped group's name is a global group's too (R-0272). Not public API.
#[doc(hidden)]
#[derive(Clone, Copy, Debug)]
pub struct IsGlobal;

/// What `G::<name>` is when the app has no global group of that name: the
/// default `#[model]` gives each of its scoped names. Not public API.
#[doc(hidden)]
#[derive(Clone, Copy, Debug)]
pub struct NotGlobal;

/// Holds only for [`NotGlobal`], so a scoped group whose name is a global
/// group's fails it. Not public API.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "a scoped group can't have a global group's name",
    label = "this scoped group would hide the global group of the same name",
    note = "rename the scoped group, or take it out of `scoped_groups` to use the global one"
)]
pub trait ScopedNameFree {}

impl ScopedNameFree for NotGlobal {}

/// Compiles only when `name` is [`NotGlobal`]. Not public API.
#[doc(hidden)]
pub fn scoped_name_free<T: ScopedNameFree>(name: &T) {
    let _ = name;
}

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

    // covers: R-0282
    #[test]
    fn a_check_ands_the_arrays_word_by_word() {
        // Bit n is bit n % 64 of word n / 64.
        let m = Bits::<3>::__from_bits(&[1, 64, 130]);
        assert_eq!(m.0, [1 << 1, 1, 1 << 2]);
        // Two masks share a group only when one word ANDs to non-zero.
        let other = Bits::<3>::__from_bits(&[0, 65, 129]);
        assert!(!m.intersects(&other));
        assert!(m.intersects(&Bits::<3>::__from_bits(&[129, 130])));
        let mut u = m;
        u.union(&other);
        assert_eq!(u.0, [0b11, 0b11, 0b110]);
        assert!(!().intersects(&()));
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
