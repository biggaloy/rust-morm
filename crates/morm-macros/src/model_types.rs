//! Step 05, type inference and decoding: the compile-time rules on a field's
//! Rust type and its column, and the borrowed `ProductRef<'r>`.
//!
//! - `usize` and `isize` are refused, naming the field (R-0200); through a
//!   type alias, they have no `SqlType`, so they don't compile either.
//! - An explicit `sql` can only widen an integer type (R-0201, R-0763): a
//!   const assertion reads the field's type through `morm::__private::Probe`,
//!   so it sees through a type alias, and names the field.
//! - `identity` needs a `smallint`, `integer` or `bigint` column (R-1131): an
//!   `sql` the macro reads, or a const assertion on the column the field's
//!   type maps to.
//! - `ProductRef<'r>` (R-0215, proof 6): the model with `String` read as
//!   `&'r str` and `Vec<u8>` as `&'r [u8]`, and `Option` of either as `Option`
//!   of the borrowed form, other types kept, decoded from a row with no
//!   allocation of its own.
//!
//! The readers and the schema metadata, which `model_core` writes, take their
//! decoder and the inferred column and range CHECK from here: [`read`],
//! [`inferred_column`] and [`range_check`].

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, format_ident, quote};
use syn::{GenericArgument, Ident, PathArguments, Type};

use crate::expand::Feature;
use crate::ir::{Kind, StructIr};
use crate::model_core::{
    ColDef, ItemDef, Literal, ModelDef, Wrapper, default_value, parse, quote_ident,
};
use crate::sql_type::{IntCol, int_column};

/// The feature's entry in [`crate::expand::FEATURES`]. It reads the keys
/// `model_core` owns, through [`parse`].
pub(crate) const FEATURE: Feature = Feature {
    name: "model types",
    kinds: &[Kind::Model],
    args: &[],
    col: &[],
    expand,
};

/// The column an explicit `sql` names, for the integer rules: the scalar
/// column, or a list's element column.
pub(crate) fn sql_column(col: &ColDef) -> Option<IntCol> {
    col.sql.as_deref().map(|sql| int_column(sql).0)
}

/// The type a field holds inside its wrapper: `T` of `OrDefault<T>`.
fn value_ty(col: &ColDef) -> TokenStream {
    let ty = &col.emit_ty;
    match col.wrapper {
        Wrapper::None => ty.to_token_stream(),
        Wrapper::OrDefault => quote!(<#ty as ::morm::__private::Wrapper>::Inner),
    }
}

/// `Probe::<T>::<item>` for the field's value type, with the fallback trait
/// in scope, as a block.
fn probe(col: &ColDef, item: &str) -> TokenStream {
    let ty = value_ty(col);
    let item = format_ident!("{item}");
    quote!({
        #[allow(unused_imports)]
        use ::morm::__private::NotRanged as _;
        ::morm::__private::Probe::<#ty>::#item
    })
}

/// Reads `col`'s field, of type `ty`, from the row at `at` (a position or a
/// name), through the decoder its type picks, built against the column its
/// `sql` names (R-0925). `ReadFromSql` must be in scope: see [`read_scope`].
pub(crate) fn read(col: &ColDef, ty: &TokenStream, at: &TokenStream) -> TokenStream {
    let code = sql_column(col).unwrap_or(IntCol::Other).code();
    let name = &col.name;
    quote!(::morm::__private::Probe::<#ty>::read::<_, { #code }>(row, #at, #name)?)
}

/// What a reader's body starts with, so [`read`] finds the `FromSql` path
/// for a type with no decoder of morm's own.
pub(crate) fn read_scope() -> TokenStream {
    quote!(
        #[allow(unused_imports)]
        use ::morm::__private::ReadFromSql as _;
    )
}

/// The column type a field with no `sql` maps to, as the schema metadata
/// names it: for an integer type the smallest column that holds it, such as
/// `numeric(20,0)` for `u64` (R-0190), and for any other type its
/// `SqlType::CAST`.
pub(crate) fn inferred_column(col: &ColDef) -> TokenStream {
    probe(col, "COLUMN")
}

/// The range CHECK a stored column needs, `__CHK_{table}_{column}_range__`,
/// as an `Option<ConstraintMeta>` expression (R-0190, R-0198, R-0199,
/// R-0202): `None` when the column holds exactly its field's type.
pub(crate) fn range_check(table: &str, col: &ColDef) -> TokenStream {
    let kind = probe(col, "KIND");
    let column = match sql_column(col) {
        Some(c) => c.tokens(),
        None => quote!(::morm::__private::own_column(KIND)),
    };
    let q = quote_ident(&col.name);
    let name = format!("__CHK_{table}_{}_range__", col.name);
    let ge = format!("CHECK ({q} >= ");
    let le = format!(" AND {q} <= ");
    let nonzero_tail = format!(" AND {q} <> 0)");
    let nonzero = format!("CHECK ({q} <> 0)");
    let nil = format!("CHECK ({q} <> '00000000-0000-0000-0000-000000000000')");
    let char_length = format!("CHECK (char_length({q}) = 1)");
    let p = quote!(::morm::__private);
    quote!({
        const KIND: #p::Kind = #kind;
        const CHECK: #p::CheckKind = #p::check_kind(KIND, #column);
        const MIN: &str = #p::min_text(KIND);
        const MAX: &str = #p::max_text(KIND);
        const PARTS: &[&str] = match CHECK {
            #p::CheckKind::None => &[],
            #p::CheckKind::Range => &[#ge, MIN, #le, MAX, ")"],
            #p::CheckKind::RangeNonZero => &[#ge, MIN, #le, MAX, #nonzero_tail],
            #p::CheckKind::NonZero => &[#nonzero],
            #p::CheckKind::NilUuid => &[#nil],
            #p::CheckKind::CharLength => &[#char_length],
        };
        const LEN: usize = #p::join_len(PARTS);
        const BYTES: &[u8] = &#p::join::<LEN>(PARTS);
        match CHECK {
            #p::CheckKind::None => ::core::option::Option::None,
            _ => ::core::option::Option::Some(#p::meta::ConstraintMeta {
                name: #name,
                kind: #p::meta::ConstraintKind::Check,
                definition: #p::utf8(BYTES),
            }),
        }
    })
}

/// `usize` or `isize` anywhere in `ty`, as in `Option<usize>` or
/// `Vec<isize>`.
fn machine_sized(ty: &Type) -> Option<&Ident> {
    match ty {
        Type::Path(p) => {
            if let Some(q) = &p.qself
                && let Some(found) = machine_sized(&q.ty)
            {
                return Some(found);
            }
            for segment in &p.path.segments {
                if segment.ident == "usize" || segment.ident == "isize" {
                    return Some(&segment.ident);
                }
                if let PathArguments::AngleBracketed(args) = &segment.arguments {
                    for arg in &args.args {
                        if let GenericArgument::Type(inner) = arg
                            && let Some(found) = machine_sized(inner)
                        {
                            return Some(found);
                        }
                    }
                }
            }
            None
        }
        Type::Array(a) => machine_sized(&a.elem),
        Type::Slice(s) => machine_sized(&s.elem),
        Type::Reference(r) => machine_sized(&r.elem),
        Type::Group(g) => machine_sized(&g.elem),
        Type::Paren(p) => machine_sized(&p.elem),
        Type::Tuple(t) => t.elems.iter().find_map(machine_sized),
        _ => None,
    }
}

/// The compile-time rules on one column: errors the macro finds, and const
/// assertions for what only the type knows.
fn rules(col: &ColDef, errors: &mut Option<syn::Error>, out: &mut TokenStream) {
    let mut refuse = |span: Span, message: String| {
        let e = syn::Error::new(span, message);
        match errors {
            Some(all) => all.combine(e),
            None => *errors = Some(e),
        }
    };
    let field = &col.path;
    // R-0200.
    if let Some(machine) = machine_sized(&col.ty) {
        refuse(
            machine.span(),
            format!(
                "`{field}` is a `{machine}`, whose size depends on the machine, so a value \
                 could fit on one build and not another. Use a fixed-width type, such as \
                 `u32`, `u64` or `i64`"
            ),
        );
        return;
    }
    let column = col.sql.as_deref().map(int_column);
    // R-1131, with an `sql`: read here.
    if col.identity
        && let (Some(sql), Some((c, list))) = (&col.sql, column)
        && (list || !c.takes_identity())
    {
        refuse(
            col.ty_span,
            format!(
                "`identity` on `{field}` needs a `smallint`, `integer` or `bigint` column, the \
                 three types Postgres allows identity on, but its `sql` is `{sql}`"
            ),
        );
        return;
    }
    // R-1131, with no `sql`: the column the field's type maps to.
    if col.identity && col.sql.is_none() {
        let inferred = inferred_column(col);
        let message = format!(
            "`identity` on `{field}` needs a `smallint`, `integer` or `bigint` column, the \
             three types Postgres allows identity on, but `{field}`'s Rust type maps to \
             another: `u64`, `i128` and `u128` map to `numeric`. Use `i64`, `i32` or `i16`, \
             or a type that maps to one of the three"
        );
        out.extend(respan(
            quote!(
                const _: () = ::core::assert!(
                    ::morm::__private::identity_column(#inferred),
                    #message
                );
            ),
            col.ty_span,
        ));
    }
    // R-0201, R-0763: an integer type's `sql` can only widen.
    if let (Some(sql), Some((c, _))) = (&col.sql, column) {
        let kind = probe(col, "KIND");
        let message = match c {
            IntCol::Other => format!(
                "`{field}` is an integer type, so its column must be an integer column that \
                 holds every value of it, or `numeric` (and for `u128`, `uuid`), but its `sql` \
                 is `{sql}`. Write `sql` as one of those, or leave it out for the smallest \
                 column that holds the type"
            ),
            IntCol::NumericRounds => format!(
                "`{field}`'s column `{sql}` doesn't hold every value of its Rust type: a \
                 negative scale rounds an integer, a scale past the precision holds none, and \
                 morm can't read modifiers that aren't integers. Write `numeric(p)` with \
                 enough digits, or leave `sql` out"
            ),
            _ => format!(
                "`{field}`'s column `{sql}` is narrower than its Rust type: a column must hold \
                 every value of the type, so an explicit `sql` can only widen (`u32` on \
                 `numeric` compiles, `u64` on `bigint` doesn't), and no value can wrap or \
                 fail at run time. Write a column that holds the whole type, or leave `sql` \
                 out for the smallest one that does, or use a narrower Rust type"
            ),
        };
        let column = c.tokens();
        out.extend(respan(
            quote!(
                const _: () = ::core::assert!(
                    ::morm::__private::holds(#kind, #column),
                    #message
                );
            ),
            col.ty_span,
        ));
    }
}

/// `tokens` with every span set to `span`, so an assertion points at the
/// field's type.
fn respan(tokens: TokenStream, span: Span) -> TokenStream {
    tokens
        .into_iter()
        .map(|mut tree| {
            if let proc_macro2::TokenTree::Group(g) = &tree {
                let mut group = proc_macro2::Group::new(g.delimiter(), respan(g.stream(), span));
                group.set_span(span);
                tree = proc_macro2::TokenTree::Group(group);
            } else {
                tree.set_span(span);
            }
            tree
        })
        .collect()
}

/// The single type argument of `ty` if its last segment is `name<..>`.
fn generic_arg<'a>(ty: &'a Type, name: &str) -> Option<&'a Type> {
    let Type::Path(p) = ty else { return None };
    if p.qself.is_some() {
        return None;
    }
    let segment = p.path.segments.last()?;
    if segment.ident != name {
        return None;
    }
    match &segment.arguments {
        PathArguments::AngleBracketed(args) if args.args.len() == 1 => match args.args.first() {
            Some(GenericArgument::Type(inner)) => Some(inner),
            _ => None,
        },
        _ => None,
    }
}

/// Whether `ty` is a plain path whose last segment is `name`, with no
/// arguments.
fn is_plain(ty: &Type, name: &str) -> bool {
    matches!(ty, Type::Path(p) if p.qself.is_none() && p.path.segments.last().is_some_and(|s| {
        s.ident == name && matches!(s.arguments, PathArguments::None)
    }))
}

/// What `ProductRef<'r>` holds for a field of type `ty`: `&'r str` for
/// `String`, `&'r [u8]` for `Vec<u8>`, `Option` of either for `Option` of
/// either, or `None` to keep the type (proof 6).
fn borrowed(ty: &Type) -> Option<TokenStream> {
    if is_plain(ty, "String") {
        return Some(quote!(&'r str));
    }
    if generic_arg(ty, "Vec").is_some_and(|e| is_plain(e, "u8")) {
        return Some(quote!(&'r [u8]));
    }
    let inner = generic_arg(ty, "Option")?;
    let b = borrowed(inner)?;
    // Option<Option<..>> isn't a field type; only one level is read.
    (generic_arg(inner, "Option").is_none()).then(|| quote!(::core::option::Option<#b>))
}

/// The bare name of a field, without `r#`.
fn bare(ident: &Ident) -> String {
    let s = ident.to_string();
    s.strip_prefix("r#").unwrap_or(&s).to_owned()
}

/// `ProductRef<'r>` and its readers, `Debug` and `Serialize` (R-0215, R-0925,
/// proof 6).
fn product_ref(ir: &StructIr, def: &ModelDef) -> TokenStream {
    let ident = &ir.ident;
    let vis = &ir.vis;
    let ref_ident = format_ident!("{}Ref", ident);
    let row = quote!(::morm::__private::tokio_postgres::Row);
    let doc = format!(
        "`{ident}` borrowed from a row: each `String` field read as `&'r str` and each \
         `Vec<u8>` as `&'r [u8]`, and `Option` of either as `Option` of the borrowed form, so \
         decoding it allocates nothing of its own. Read many rows and serialize each straight \
         out with it; read `{ident}` to keep a row past the row it came from."
    );
    // Each read column's position among the result columns.
    let mut positions = vec![None; def.cols.len()];
    let mut n = 0usize;
    for (i, c) in def.cols.iter().enumerate() {
        if c.read() {
            positions[i] = Some(n);
            n += 1;
        }
    }
    // A column field's type in the borrowed struct, and its value when the
    // model doesn't read it (a `deprecated` field).
    let col_ty = |c: &ColDef| -> (TokenStream, bool) {
        if c.flat.is_none()
            && let Some(b) = borrowed(&c.ty)
        {
            return (b, true);
        }
        (c.emit_ty.to_token_stream(), false)
    };
    let unread = |c: &ColDef, mapped: bool| -> TokenStream {
        if !mapped {
            return default_value(c);
        }
        if c.option {
            return quote!(::core::option::Option::None);
        }
        // A quoted literal default, as the model's `Default` holds it.
        if let Some((Literal::Str(s), _)) = &c.literal {
            return quote!(#s);
        }
        quote!(::core::default::Default::default())
    };
    let mut fields = Vec::new();
    let mut debug = Vec::new();
    let mut serialized = Vec::new();
    for item in &def.items {
        match *item {
            ItemDef::Col(i) => {
                let c = &def.cols[i];
                let (ty, _) = col_ty(c);
                let f = &c.field;
                let field_vis = ir
                    .fields
                    .iter()
                    .find(|x| x.ident == *f)
                    .map(|x| x.vis.to_token_stream());
                let docs = ir
                    .fields
                    .iter()
                    .find(|x| x.ident == *f)
                    .map(|x| {
                        x.attrs
                            .iter()
                            .filter(|a| a.path().is_ident("doc"))
                            .map(ToTokens::to_token_stream)
                            .collect::<TokenStream>()
                    })
                    .unwrap_or_default();
                fields.push(quote!(#docs #field_vis #f: #ty));
                debug.push(f.clone());
                if !c.deprecated {
                    serialized.push(f.clone());
                }
            }
            ItemDef::Flat(j) => {
                let flat = &def.flats[j];
                let (f, path) = (&flat.field, &flat.path);
                let field_vis = ir
                    .fields
                    .iter()
                    .find(|x| x.ident == *f)
                    .map(|x| x.vis.to_token_stream());
                fields.push(quote!(#field_vis #f: #path));
                debug.push(f.clone());
                serialized.push(f.clone());
            }
        }
    }
    let reads = |how: &dyn Fn(usize, &ColDef) -> TokenStream| -> Vec<TokenStream> {
        def.items
            .iter()
            .map(|item| match *item {
                ItemDef::Col(i) => {
                    let c = &def.cols[i];
                    let f = &c.field;
                    let (ty, mapped) = col_ty(c);
                    let v = match positions[i] {
                        Some(at) => read(c, &ty, &how(at, c)),
                        None => unread(c, mapped),
                    };
                    quote!(#f: #v)
                }
                ItemDef::Flat(j) => {
                    let flat = &def.flats[j];
                    let (f, path) = (&flat.field, &flat.path);
                    let values = flat.cols.clone().map(|i| {
                        let c = &def.cols[i];
                        match positions[i] {
                            Some(at) => read(c, &c.emit_ty.to_token_stream(), &how(at, c)),
                            None => default_value(c),
                        }
                    });
                    quote!(#f: #path::__morm_new(#(#values),*))
                }
            })
            .collect()
    };
    let by_position = reads(&|at, _| quote!(#at));
    let by_name = reads(&|_, c| {
        let n = &c.name;
        quote!(#n)
    });
    let by_decoder = reads(&|at, _| quote!(decoders.slot(#at).column));
    let scope = read_scope();
    let debug_fields = debug.iter().map(|f| {
        let name = bare(f);
        quote!(.field(#name, &self.#f))
    });
    let rust_name = ref_ident.to_string();
    let n_serialized = serialized.len();
    let serialize_fields = serialized.iter().map(|f| {
        let name = bare(f);
        quote!(::morm::__private::serde::ser::SerializeStruct::serialize_field(&mut s, #name, &self.#f)?;)
    });
    quote!(
        #[doc = #doc]
        #vis struct #ref_ident<'r> {
            #(#fields,)*
            /// Ties the struct to the row it borrows from. Not public API.
            #[doc(hidden)]
            pub __morm_row: ::core::marker::PhantomData<&'r ()>,
        }

        impl<'r> #ref_ident<'r> {
            /// Reads a row whose columns are in `SELECT`'s order, by position.
            pub fn from_row(row: &'r #row) -> ::morm::Result<Self> {
                #scope
                ::core::result::Result::Ok(#ref_ident {
                    #(#by_position,)*
                    __morm_row: ::core::marker::PhantomData,
                })
            }

            /// Reads a row by column name, whatever the columns' order, as
            /// a raw query's rows are read.
            pub fn from_row_named(row: &'r #row) -> ::morm::Result<Self> {
                #scope
                ::core::result::Result::Ok(#ref_ident {
                    #(#by_name,)*
                    __morm_row: ::core::marker::PhantomData,
                })
            }

            /// Reads a row through the decoders a statement chose, once,
            /// when it was prepared.
            pub fn from_row_as(
                row: &'r #row,
                decoders: &::morm::Decoders<#ident>,
            ) -> ::morm::Result<Self> {
                #scope
                ::core::result::Result::Ok(#ref_ident {
                    #(#by_decoder,)*
                    __morm_row: ::core::marker::PhantomData,
                })
            }
        }

        impl ::core::fmt::Debug for #ref_ident<'_> {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.debug_struct(#rust_name)
                    #(#debug_fields)*
                    .finish()
            }
        }

        impl ::morm::__private::serde::Serialize for #ref_ident<'_> {
            fn serialize<S: ::morm::__private::serde::Serializer>(
                &self,
                serializer: S,
            ) -> ::core::result::Result<S::Ok, S::Error> {
                let mut s = ::morm::__private::serde::Serializer::serialize_struct(
                    serializer,
                    #rust_name,
                    #n_serialized,
                )?;
                #(#serialize_fields)*
                ::morm::__private::serde::ser::SerializeStruct::end(s)
            }
        }
    )
}

/// Appends step 05's items for `ir`. A model `parse` refuses is left to
/// `model_core`, which reports why.
fn expand(ir: &StructIr, out: &mut TokenStream) -> syn::Result<()> {
    let Ok(def) = parse(ir) else {
        return Ok(());
    };
    let mut errors = None;
    let mut asserts = TokenStream::new();
    for col in &def.cols {
        rules(col, &mut errors, &mut asserts);
    }
    if let Some(e) = errors {
        return Err(e);
    }
    out.extend(asserts);
    out.extend(product_ref(ir, &def));
    Ok(())
}
