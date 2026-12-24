//! Step 08: groups (R-0266 to R-0290, proof 3).
//!
//! - `morm::groups!(admin, staff)`: the app's global groups, `sudo` always
//!   bit 0 and the others numbered in the order listed. It emits the app's
//!   mask, a newtype over `Bits<N>` with `N` the fewest words that fit, and
//!   `G`, both a struct with one `GlobalGroup<Mask>` field per group and a
//!   constant of it, so one `use crate::groups::G;` brings in both.
//! - `#[model(groups, sudo, scoped_groups)]` and `#[col(groups, sudo)]`: a
//!   name in `scoped_groups` is the model's own, any other resolves to `G`,
//!   so a typo is a compile error. The model's `Global` is the app's mask
//!   when it names a global group, else `()`; its `Scoped` is `Bits<N>` for
//!   its scoped groups, else `()`.
//! - Per model and per view: the hidden group table (`ModelGroups`), one
//!   mask per grouped field, `groups()`, `group_fields(..)`, and with
//!   scoped groups `Model::G`, one `Mask<Model>` per scoped group.
//! - `#[view(.., groups = "..")]`, read in `views`, takes its fields from
//!   [`Groups::fields`].

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote, quote_spanned};
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::{Ident, Token};

use crate::expand::{Feature, no_constraints};
use crate::ir::{Kind, StructIr};
use crate::model_core::{Errors, bare, flag, text};

/// The feature's entry in [`crate::expand::FEATURES`].
pub(crate) const FEATURE: Feature = Feature {
    name: "groups",
    kinds: &[Kind::Model],
    args: &["groups", "sudo", "scoped_groups"],
    col: &["groups", "sudo"],
    expand,
    constraints: no_constraints,
    reader: None,
};

/// The built-in global group, always bit 0 (R-0270).
const SUDO: &str = "sudo";

/// `G`'s own function, `G::from_names`, which a group's name can't be, since
/// each group is also an inherent constant of `G`.
const FROM_NAMES: &str = "from_names";

/// The prefix of the hidden items `groups!` writes on `G`, which a group's
/// name can't start with.
const HIDDEN: &str = "__morm";

/// The most groups of one kind: a group's number is a `u16` (`MaskBits`).
const MAX_GROUPS: usize = 1 << 16;

/// The fewest 64-bit words that hold `count` groups (R-0283).
fn words(count: usize) -> usize {
    count.div_ceil(64)
}

/// Why `name` can't be a group's name, if it can't: a group is a field of
/// `G` or `Model::G`, so its name is a plain identifier.
fn bad_name(name: &str) -> Option<String> {
    if name.starts_with("r#") || syn::parse_str::<Ident>(name).is_err() {
        return Some(format!(
            "`{name}` isn't a group name: a group's name is a plain Rust identifier, not a \
             keyword, since it's a field of `G`"
        ));
    }
    if name == FROM_NAMES {
        return Some(format!(
            "`{name}` isn't a group name: `G::from_names` converts stored names to a mask"
        ));
    }
    if name.starts_with(HIDDEN) {
        return Some(format!(
            "`{name}` isn't a group name: names starting `{HIDDEN}` are morm's own"
        ));
    }
    None
}

// ---------------------------------------------------------------------------
// morm::groups!

/// The expansion of `morm::groups!(..)`.
pub(crate) fn global_groups(input: TokenStream) -> TokenStream {
    match global_groups_inner(input) {
        Ok(out) => out,
        Err(e) => e.to_compile_error(),
    }
}

fn global_groups_inner(input: TokenStream) -> syn::Result<TokenStream> {
    let listed = Punctuated::<Ident, Token![,]>::parse_terminated
        .parse2(input)
        .map_err(|e| {
            syn::Error::new(
                e.span(),
                format!(
                    "{e}: `morm::groups!` lists the app's global groups, separated by commas, \
                     as in `morm::groups!(admin, staff, moderator)`"
                ),
            )
        })?;
    let mut errors = Errors::default();
    let mut names: Vec<Ident> = vec![Ident::new(SUDO, Span::call_site())];
    for ident in listed {
        let name = ident.to_string();
        if name == SUDO {
            errors.push(syn::Error::new(
                ident.span(),
                "`sudo` is always a global group, bit 0, so it isn't listed",
            ));
            continue;
        }
        if let Some(why) = bad_name(&name) {
            errors.push(syn::Error::new(ident.span(), why));
            continue;
        }
        if names.iter().any(|n| *n == name) {
            errors.push(syn::Error::new(
                ident.span(),
                format!("`{name}` is listed twice"),
            ));
            continue;
        }
        names.push(ident);
    }
    if names.len() > MAX_GROUPS {
        errors.push(syn::Error::new(
            Span::call_site(),
            format!(
                "`morm::groups!` lists {} groups with `sudo`: a group's number is a `u16`, \
                 so there can be at most {MAX_GROUPS}",
                names.len()
            ),
        ));
    }
    errors.finish()?;
    let n = words(names.len());
    let bits = (0..names.len()).map(|b| u16::try_from(b).expect("checked above"));
    let strs: Vec<String> = names.iter().map(ToString::to_string).collect();
    let bits_list: Vec<u16> = bits.collect();
    Ok(quote!(
        /// The app's global group mask, from `morm::groups!`: one bit per
        /// group, `sudo` at bit 0. Build one with `Mask::new().with(G.admin)`,
        /// or from stored names with `Mask::from_names`.
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub struct Mask(pub ::morm::Bits<#n>);

        impl ::morm::MaskBits for Mask {
            const EMPTY: Self = Mask(<::morm::Bits<#n> as ::morm::MaskBits>::EMPTY);

            fn set(&mut self, bit: u16) {
                ::morm::MaskBits::set(&mut self.0, bit)
            }

            fn has(&self, bit: u16) -> bool {
                ::morm::MaskBits::has(&self.0, bit)
            }
        }

        impl ::morm::__private::MaskOps for Mask {
            fn union(&mut self, other: &Self) {
                ::morm::__private::MaskOps::union(&mut self.0, &other.0)
            }

            fn intersects(&self, other: &Self) -> bool {
                ::morm::__private::MaskOps::intersects(&self.0, &other.0)
            }
        }

        impl ::morm::GroupMask for Mask {}

        impl Mask {
            /// The mask with no group in it.
            pub const fn new() -> Self {
                Mask(<::morm::Bits<#n> as ::morm::MaskBits>::EMPTY)
            }

            /// The mask with `group` added.
            #[must_use]
            pub fn with(mut self, group: ::morm::GlobalGroup<Mask>) -> Self {
                ::morm::MaskBits::set(&mut self.0, group.bit());
                self
            }

            /// Whether the mask holds `group`.
            pub fn contains(&self, group: ::morm::GlobalGroup<Mask>) -> bool {
                ::morm::MaskBits::has(&self.0, group.bit())
            }

            /// The mask holding the groups `names` names (R-0290). Group
            /// numbers change when the list changes, so store names, never
            /// masks, and convert them here. An unknown name is an error.
            pub fn from_names<I>(names: I) -> ::core::result::Result<Self, ::morm::UnknownGroup>
            where
                I: ::core::iter::IntoIterator,
                I::Item: ::core::convert::AsRef<str>,
            {
                ::morm::__private::mask_from_names(Mask::new(), names, |mask, name| {
                    ::morm::MaskBits::set(&mut mask.0, G::__morm_bit(name)?);
                    ::core::option::Option::Some(())
                })
            }
        }

        impl ::core::ops::BitOr<::morm::GlobalGroup<Mask>> for Mask {
            type Output = Mask;

            fn bitor(self, group: ::morm::GlobalGroup<Mask>) -> Mask {
                self.with(group)
            }
        }

        impl ::core::ops::BitOr for Mask {
            type Output = Mask;

            fn bitor(mut self, other: Mask) -> Mask {
                ::morm::__private::MaskOps::union(&mut self, &other);
                self
            }
        }

        impl<M: ::morm::__private::ModelGroups> ::core::ops::BitOr<::morm::Mask<M>> for Mask
        where
            M::Global: ::morm::__private::TakesGlobal<Mask>,
        {
            type Output = ::morm::Mask<M>;

            fn bitor(self, mask: ::morm::Mask<M>) -> ::morm::Mask<M> {
                mask.__with_global(&self)
            }
        }

        impl ::morm::__private::TakesGlobal<Mask> for Mask {
            fn take(&mut self, global: &Mask) {
                ::morm::__private::MaskOps::union(self, global)
            }
        }

        impl ::morm::__private::TakesGlobal<Mask> for () {
            fn take(&mut self, _global: &Mask) {}
        }

        impl ::core::convert::From<::morm::GlobalGroup<Mask>> for Mask {
            fn from(group: ::morm::GlobalGroup<Mask>) -> Self {
                Mask::new().with(group)
            }
        }

        impl ::core::default::Default for Mask {
            fn default() -> Self {
                Mask::new()
            }
        }

        /// The app's global groups, one field per group: `G.admin`. `sudo`
        /// is always there, at bit 0.
        #[derive(Clone, Copy, Debug)]
        pub struct G {
            #(
                #[doc = concat!("The `", #strs, "` group.")]
                pub #names: ::morm::GlobalGroup<Mask>,
            )*
        }

        /// The app's global groups: `G.admin`.
        pub const G: G = G {
            #(#names: ::morm::GlobalGroup::new(#bits_list),)*
        };

        impl ::morm::GlobalGroups for G {
            type Mask = Mask;
        }

        impl G {
            #(
                #[doc(hidden)]
                #[allow(non_upper_case_globals)]
                pub const #names: ::morm::__private::IsGlobal = ::morm::__private::IsGlobal;
            )*

            /// The mask holding the groups `names` names, as
            /// `Mask::from_names` (R-0290): `G::from_names(&claims.roles)?`.
            pub fn from_names<I>(names: I) -> ::core::result::Result<Mask, ::morm::UnknownGroup>
            where
                I: ::core::iter::IntoIterator,
                I::Item: ::core::convert::AsRef<str>,
            {
                Mask::from_names(names)
            }

            /// The mask holding `bits`, for `#[model]`'s constants.
            #[doc(hidden)]
            pub const fn __morm_mask(&self, bits: &[u16]) -> Mask {
                Mask(::morm::Bits::<#n>::__from_bits(bits))
            }

            /// A group's bit, by its name.
            #[doc(hidden)]
            pub fn __morm_bit(name: &str) -> ::core::option::Option<u16> {
                match name {
                    #(#strs => ::core::option::Option::Some(#bits_list),)*
                    _ => ::core::option::Option::None,
                }
            }
        }
    ))
}

// ---------------------------------------------------------------------------
// #[model] and #[view]

/// One group name as a model writes it, resolved.
#[derive(Clone)]
pub(crate) struct Name {
    pub(crate) name: String,
    pub(crate) span: Span,
    /// The scoped group's number, or `None` for a global group.
    pub(crate) scoped: Option<u16>,
}

impl Name {
    /// `G.<name>` for a global group, spanned where the name is written so
    /// a typo's error points there (R-0272).
    fn global(&self) -> TokenStream {
        let ident = Ident::new(&self.name, self.span);
        quote_spanned!(self.span=> G.#ident)
    }
}

/// A model's groups, read from its attributes.
pub(crate) struct Groups {
    /// `scoped_groups`, in order: each one's number is its position.
    pub(crate) scoped: Vec<(String, Span)>,
    /// What `#[model(groups, sudo)]` names: only global groups (R-0274).
    pub(crate) model: Vec<Name>,
    /// Each field's groups, in field order, by the field's name: its own,
    /// or else the model's; empty for a field open to everyone.
    pub(crate) fields: Vec<(String, Vec<Name>)>,
    /// Whether the model or a field names a global group, so its `Global`
    /// is the app's mask.
    pub(crate) uses_global: bool,
}

/// A comma-separated list of group names, as `groups = "admin, staff"`
/// writes it, each checked to be a name, once.
fn listed(args: &[syn::Meta], k: &str, errors: &mut Errors) -> Vec<(String, Span)> {
    let Some((text, span)) = errors.check(text(args, k)).flatten() else {
        return Vec::new();
    };
    let mut out: Vec<(String, Span)> = Vec::new();
    for name in text.split(',').map(str::trim) {
        if name.is_empty() {
            errors.push(syn::Error::new(
                span,
                format!(
                    "`{k}` lists group names, separated by commas, as in `{k} = \"admin, staff\"`"
                ),
            ));
            return out;
        }
        if let Some(why) = bad_name(name) {
            errors.push(syn::Error::new(span, why));
            continue;
        }
        if out.iter().any(|(n, _)| n == name) {
            errors.push(syn::Error::new(span, format!("`{k}` lists `{name}` twice")));
            continue;
        }
        out.push((name.to_owned(), span));
    }
    out
}

impl Groups {
    /// Reads the model's groups, pushing what's wrong to `errors`.
    pub(crate) fn read(ir: &StructIr, errors: &mut Errors) -> Groups {
        let scoped = listed(&ir.args, "scoped_groups", errors);
        for (name, span) in &scoped {
            if name == SUDO {
                errors.push(syn::Error::new(
                    *span,
                    "`sudo` is a global group, always there, so it can't be a scoped one",
                ));
            }
        }
        if scoped.len() > MAX_GROUPS {
            errors.push(syn::Error::new(
                scoped[0].1,
                format!(
                    "`scoped_groups` lists {} groups: a group's number is a `u16`, so there \
                     can be at most {MAX_GROUPS}",
                    scoped.len()
                ),
            ));
        }
        let mut g = Groups {
            scoped,
            model: Vec::new(),
            fields: Vec::new(),
            uses_global: false,
        };
        let mut model = g.names(&ir.args, errors);
        model.retain(|n| {
            if n.scoped.is_some() {
                errors.push(syn::Error::new(
                    n.span,
                    format!(
                        "`#[model(groups = ..)]` takes only global groups, but `{}` is one of \
                         this model's `scoped_groups`, which apply to its fields only: write \
                         `#[col(groups = \"{}\")]` on each field it guards",
                        n.name, n.name
                    ),
                ));
                false
            } else {
                true
            }
        });
        g.model = model;
        for field in &ir.fields {
            let own = g.names(&field.col, errors);
            let groups = if own.is_empty() { g.model.clone() } else { own };
            g.fields.push((bare(&field.ident), groups));
        }
        g.uses_global = g
            .model
            .iter()
            .chain(g.fields.iter().flat_map(|(_, n)| n))
            .any(|n| n.scoped.is_none());
        g
    }

    /// `groups` and `sudo` among `metas`, resolved: a name in
    /// `scoped_groups` is scoped, any other global (R-0272).
    fn names(&self, metas: &[syn::Meta], errors: &mut Errors) -> Vec<Name> {
        let mut out: Vec<Name> = listed(metas, "groups", errors)
            .into_iter()
            .map(|(name, span)| self.resolve(name, span))
            .collect();
        if let Some(meta) = metas
            .iter()
            .find(|m| m.path().is_ident(SUDO))
            .filter(|_| errors.check(flag(metas, SUDO)).unwrap_or(false))
        {
            if out.iter().any(|n| n.name == SUDO) {
                errors.push(syn::Error::new_spanned(
                    meta,
                    "`sudo` is also in `groups`: write it once",
                ));
            } else {
                out.push(Name {
                    name: SUDO.to_owned(),
                    span: syn::spanned::Spanned::span(meta),
                    scoped: None,
                });
            }
        }
        out
    }

    /// One name, resolved.
    pub(crate) fn resolve(&self, name: String, span: Span) -> Name {
        let scoped = self
            .scoped
            .iter()
            .position(|(s, _)| *s == name)
            .map(|i| u16::try_from(i).unwrap_or(u16::MAX));
        Name { name, span, scoped }
    }

    /// The model's `Global` and `Scoped` types (R-0283, proof 3).
    pub(crate) fn mask_types(&self) -> (TokenStream, TokenStream) {
        let global = if self.uses_global {
            quote!(<G as ::morm::GlobalGroups>::Mask)
        } else {
            quote!(())
        };
        let scoped = if self.scoped.is_empty() {
            quote!(())
        } else {
            let n = words(self.scoped.len());
            quote!(::morm::Bits<#n>)
        };
        (global, scoped)
    }

    /// The groups the model lists, each once: global ones in the order
    /// first written, then its scoped ones.
    fn all(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for n in self
            .model
            .iter()
            .chain(self.fields.iter().flat_map(|(_, n)| n))
        {
            if n.scoped.is_none() && !out.contains(&n.name) {
                out.push(n.name.clone());
            }
        }
        out.extend(self.scoped.iter().map(|(s, _)| s.clone()));
        out
    }

    /// A `Mask<owner>` constant holding `names`.
    fn mask(&self, owner: &Ident, names: &[&Name]) -> TokenStream {
        let global = if self.uses_global {
            let bits = names.iter().filter(|n| n.scoped.is_none()).map(|n| {
                let g = n.global();
                quote!(#g.bit())
            });
            quote!(G.__morm_mask(&[#(#bits),*]))
        } else {
            quote!(())
        };
        let scoped = if self.scoped.is_empty() {
            quote!(())
        } else {
            let n = words(self.scoped.len());
            let bits = names.iter().filter_map(|n| n.scoped);
            quote!(::morm::Bits::<#n>::__from_bits(&[#(#bits),*]))
        };
        quote!(::morm::Mask::<#owner>::__from_parts(#global, #scoped))
    }

    /// The group items of `owner`, the model or one of its views, whose
    /// fields are `fields` (names, in order): the group table, `groups()`,
    /// `group_fields(..)`, and with scoped groups `owner::G` (R-0220,
    /// R-0280, R-0286, R-0287).
    pub(crate) fn owner_items(
        &self,
        owner: &Ident,
        vis: &syn::Visibility,
        fields: &[String],
        view: bool,
    ) -> TokenStream {
        let mine: Vec<&(String, Vec<Name>)> = fields
            .iter()
            .filter_map(|f| self.fields.iter().find(|(n, _)| n == f))
            .collect();
        let grouped: Vec<&&(String, Vec<Name>)> =
            mine.iter().filter(|(_, g)| !g.is_empty()).collect();
        let grouped_names = grouped.iter().map(|(n, _)| n);
        let masks = grouped.iter().map(|(_, g)| {
            let names: Vec<&Name> = g.iter().collect();
            self.mask(owner, &names)
        });
        let all: Vec<String> = self
            .all()
            .into_iter()
            .filter(|g| !view || mine.iter().any(|(_, ns)| ns.iter().any(|n| n.name == *g)))
            .collect();
        let arms = all.iter().map(|g| {
            let members = mine
                .iter()
                .filter(|(_, ns)| ns.iter().any(|n| n.name == *g))
                .map(|(f, _)| f);
            quote!(#g => &[#(#members),*],)
        });
        let scoped_arms = self.scoped.iter().enumerate().map(|(i, (s, _))| {
            let i = u16::try_from(i).unwrap_or(u16::MAX);
            quote!(#s => ::core::option::Option::Some(#i),)
        });
        let global_bit = if self.uses_global {
            quote!(G::__morm_bit(name).map(::core::option::Option::Some))
        } else if !self.scoped.is_empty() {
            quote!(G::__morm_bit(name).map(|_| ::core::option::Option::None))
        } else {
            // No `G` needed, so the only global name known is `sudo` (R-0270).
            quote!(match name {
                #SUDO => ::core::option::Option::Some(::core::option::Option::None),
                _ => ::core::option::Option::None,
            })
        };
        let has_groups = self.uses_global || !self.scoped.is_empty();
        let what = if view { "view" } else { "model" };
        let groups_doc = format!(
            "The {what}'s groups: global ones in the order first written, then scoped ones."
        );
        let fields_doc = format!(
            "The {what}'s fields in `group`, in field order: empty for a name that isn't one \
             of its groups."
        );
        let scoped_items = (!self.scoped.is_empty()).then(|| {
            let ty = format_ident!("__{}Groups", owner);
            let idents: Vec<Ident> = self
                .scoped
                .iter()
                .map(|(s, span)| Ident::new(s, *span))
                .collect();
            let docs = self
                .scoped
                .iter()
                .map(|(s, _)| format!("The `{s}` scoped group."));
            let values = self.scoped.iter().map(|(s, span)| {
                let n = self.resolve(s.clone(), *span);
                self.mask(owner, &[&n])
            });
            quote!(
                /// The scoped groups of one model, as its `G` holds them.
                #[doc(hidden)]
                #[allow(non_camel_case_types)]
                #[derive(Clone, Copy)]
                #vis struct #ty {
                    #(
                        #[doc = #docs]
                        pub #idents: ::morm::Mask<#owner>,
                    )*
                }

                impl #owner {
                    /// Its scoped groups, each a mask of this type only:
                    /// `Self::G.billing`.
                    pub const G: #ty = #ty { #(#idents: #values,)* };
                }
            )
        });
        quote!(
            impl ::morm::__private::ModelGroups for #owner {
                const HAS_GROUPS: bool = #has_groups;
                const GROUPED_FIELDS: &'static [&'static str] = &[#(#grouped_names),*];
                const GROUPED_MASKS: &'static [::morm::Mask<Self>] = &[#(#masks),*];

                fn scoped_bit(name: &str) -> ::core::option::Option<u16> {
                    match name {
                        #(#scoped_arms)*
                        _ => ::core::option::Option::None,
                    }
                }

                fn global_bit(name: &str) -> ::core::option::Option<::core::option::Option<u16>> {
                    let _ = name;
                    #global_bit
                }
            }

            impl #owner {
                #[doc = #groups_doc]
                pub const fn groups() -> &'static [&'static str] {
                    &[#(#all),*]
                }

                #[doc = #fields_doc]
                pub fn group_fields(group: &str) -> &'static [&'static str] {
                    match group {
                        #(#arms)*
                        _ => &[],
                    }
                }
            }

            #scoped_items
        )
    }

    /// A `groups` view's check: each global name it lists is a field of
    /// `G`, so a typo fails (R-0272, R-0275).
    pub(crate) fn view_checks(&self, names: &[Name]) -> TokenStream {
        let globals = names
            .iter()
            .filter(|n| n.scoped.is_none())
            .map(Name::global);
        quote!(
            #[allow(dead_code)]
            const _: () = {
                #(let _ = #globals;)*
            };
        )
    }

    /// The model's compile-time checks: each global name is a field of `G`,
    /// so a typo fails, and no scoped name is one (R-0272).
    fn checks(&self) -> TokenStream {
        let globals = self
            .model
            .iter()
            .chain(self.fields.iter().flat_map(|(_, n)| n))
            .filter(|n| n.scoped.is_none())
            .map(Name::global);
        let scoped: Vec<Ident> = self
            .scoped
            .iter()
            .map(|(s, span)| Ident::new(s, *span))
            .collect();
        let hides = (!scoped.is_empty()).then(|| {
            let uses = self.scoped.iter().map(|(s, span)| {
                let ident = Ident::new(s, *span);
                quote_spanned!(*span=> ::morm::__private::scoped_name_free(&G::#ident);)
            });
            quote!(
                const _: () = {
                    #[allow(non_upper_case_globals, dead_code)]
                    trait __MormScopedGroups {
                        #(const #scoped: ::morm::__private::NotGlobal = ::morm::__private::NotGlobal;)*
                    }
                    impl __MormScopedGroups for G {}
                    #[allow(dead_code)]
                    fn __morm_scoped_groups() {
                        #(#uses)*
                    }
                };
            )
        });
        quote!(
            #[allow(dead_code)]
            const _: () = {
                #(let _ = #globals;)*
            };
            #hides
        )
    }
}

/// Appends the model's group items.
fn expand(ir: &StructIr, out: &mut TokenStream) -> syn::Result<()> {
    let mut errors = Errors::default();
    let groups = Groups::read(ir, &mut errors);
    errors.finish()?;
    let fields: Vec<String> = ir.fields.iter().map(|f| bare(&f.ident)).collect();
    out.extend(groups.checks());
    out.extend(groups.owner_items(&ir.ident, &ir.vis, &fields, false));
    Ok(())
}

/// The model's `Global` and `Scoped` types, for `model_core`'s `Model`
/// impl: `()` for both while its groups have errors, which [`expand`]
/// reports.
pub(crate) fn mask_types(ir: &StructIr) -> (TokenStream, TokenStream) {
    let mut errors = Errors::default();
    let groups = Groups::read(ir, &mut errors);
    if errors.0.is_some() {
        return (quote!(()), quote!(()));
    }
    groups.mask_types()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_fit_the_groups() {
        assert_eq!(words(1), 1);
        assert_eq!(words(64), 1);
        assert_eq!(words(65), 2);
        assert_eq!(words(128), 2);
        assert_eq!(words(129), 3);
    }

    #[test]
    fn group_names_are_plain_identifiers() {
        assert!(bad_name("admin").is_none());
        assert!(bad_name("type").is_some());
        assert!(bad_name("r#type").is_some());
        assert!(bad_name("two words").is_some());
        assert!(bad_name("__morm_mask").is_some());
        assert!(bad_name("from_names").is_some());
    }
}
