//! The `#[typescript]` attribute of
//! [`laravel-typescript-transformer`](https://docs.rs/laravel-typescript-transformer).
//!
//! Use the attribute through `laravel_typescript_transformer::typescript`, which documents it.

use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{ToTokens, format_ident, quote};
use syn::parse::{Parse, ParseStream, Parser};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{
    Attribute, Field, Fields, GenericArgument, GenericParam, Generics, Ident, Item, ItemEnum,
    ItemStruct, LitStr, Meta, Path, PathArguments, Token, Type, parse_quote,
};

/// Marks a struct or an enum for the generated TypeScript file. See
/// `laravel_typescript_transformer::typescript`.
#[proc_macro_attribute]
pub fn typescript(args: TokenStream, input: TokenStream) -> TokenStream {
    let result = Options::parse
        .parse(args)
        .and_then(|options| syn::parse::<Item>(input).map(|item| (options, item)))
        .and_then(|(options, item)| expand(&options, item));

    match result {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

/// `#[typescript(rename = "..", optional_fields, crate = "..")]`.
struct Options {
    rename: Option<LitStr>,
    optional_fields: bool,
    krate: Path,
}

impl Parse for Options {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut options = Self {
            rename: None,
            optional_fields: false,
            krate: parse_quote!(::laravel_typescript_transformer),
        };
        for meta in Punctuated::<Meta, Token![,]>::parse_terminated(input)? {
            match &meta {
                Meta::Path(path) if path.is_ident("optional_fields") => {
                    options.optional_fields = true;
                }
                Meta::NameValue(value) if value.path.is_ident("rename") => {
                    options.rename = Some(string(&value.value)?);
                }
                Meta::NameValue(value) if value.path.is_ident("crate") => {
                    options.krate = string(&value.value)?.parse()?;
                }
                _ => {
                    return Err(syn::Error::new_spanned(
                        meta,
                        "`#[typescript]` takes `rename = \"..\"`, `optional_fields` and `crate = \"..\"`",
                    ));
                }
            }
        }
        Ok(options)
    }
}

fn string(expr: &syn::Expr) -> syn::Result<LitStr> {
    match expr {
        syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Str(lit),
            ..
        }) => Ok(lit.clone()),
        _ => Err(syn::Error::new_spanned(expr, "expected a string literal")),
    }
}

/// What the registration tells the transformers about the item.
#[derive(Clone, Copy)]
enum Kind {
    Model,
    Enum,
    Struct,
}

fn expand(options: &Options, item: Item) -> syn::Result<TokenStream2> {
    match item {
        Item::Struct(item) => {
            reject_expanded(&item.attrs)?;
            if has_attribute(&item.attrs, "model") {
                expand_model(options, item)
            } else {
                expand_struct(options, item)
            }
        }
        Item::Enum(item) => {
            reject_expanded(&item.attrs)?;
            expand_enum(options, item)
        }
        item => Err(syn::Error::new_spanned(
            item,
            "`#[typescript]` marks a struct or an enum",
        )),
    }
}

/// Fail for an item that `#[model]`, `#[join_row]` or `#[morph]` already expanded, which happens
/// when `#[typescript]` is written below them.
fn reject_expanded(attrs: &[Attribute]) -> syn::Result<()> {
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
        if attr.to_token_stream().to_string().contains("__serde") {
            return Err(syn::Error::new_spanned(
                attr,
                "write `#[typescript]` above `#[model]`, `#[join_row]` and `#[morph]`, so it reads the struct as written",
            ));
        }
    }
    Ok(())
}

/// Whether one of `attrs` is the attribute `name`, written alone or as a path such as
/// `laravel::model::model`.
fn has_attribute(attrs: &[Attribute], name: &str) -> bool {
    attrs.iter().any(|attr| {
        attr.path()
            .segments
            .last()
            .is_some_and(|segment| segment.ident == name)
    })
}

// ---------------------------------------------------------------------------------------------
// Field attributes
// ---------------------------------------------------------------------------------------------

/// `#[typescript(type = "..", skip)]` on a field or a variant.
#[derive(Default)]
struct FieldOptions {
    ty: Option<LitStr>,
    skip: bool,
}

/// Removes the `#[typescript(..)]` attributes from `attrs` and reads them.
fn take_field_options(attrs: &mut Vec<Attribute>) -> syn::Result<FieldOptions> {
    let mut options = FieldOptions::default();
    let mut error = None;
    attrs.retain(|attr| {
        if !attr.path().is_ident("typescript") {
            return true;
        }
        let result = attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("type") {
                options.ty = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("skip") {
                options.skip = true;
            } else {
                return Err(
                    meta.error("a field's `#[typescript]` takes `type = \"..\"` and `skip`")
                );
            }
            Ok(())
        });
        if let Err(result) = result {
            error.get_or_insert(result);
        }
        false
    });
    match error {
        Some(error) => Err(error),
        None => Ok(options),
    }
}

/// What a field's `#[serde(..)]` attributes change in its serialized form.
#[derive(Default)]
struct SerdeField {
    rename: Option<LitStr>,
    skip: bool,
    skip_if: Option<String>,
    flatten: bool,
}

fn serde_field(attrs: &[Attribute]) -> syn::Result<SerdeField> {
    let mut serde = SerdeField::default();
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("rename") {
                if meta.input.peek(Token![=]) {
                    serde.rename = Some(meta.value()?.parse()?);
                } else {
                    meta.parse_nested_meta(|direction| {
                        let value: LitStr = direction.value()?.parse()?;
                        if direction.path.is_ident("serialize") {
                            serde.rename = Some(value);
                        }
                        Ok(())
                    })?;
                }
            } else if meta.path.is_ident("skip") || meta.path.is_ident("skip_serializing") {
                serde.skip = true;
            } else if meta.path.is_ident("skip_serializing_if") {
                let predicate: LitStr = meta.value()?.parse()?;
                serde.skip_if = Some(predicate.value().replace(' ', ""));
            } else if meta.path.is_ident("flatten") {
                serde.flatten = true;
            } else {
                skip_meta(&meta)?;
            }
            Ok(())
        })?;
    }
    Ok(serde)
}

/// Consumes the value of a nested meta item that the caller doesn't read.
fn skip_meta(meta: &syn::meta::ParseNestedMeta<'_>) -> syn::Result<()> {
    if meta.input.peek(Token![=]) {
        meta.value()?.parse::<syn::Expr>()?;
    } else if meta.input.peek(syn::token::Paren) {
        meta.input.parse::<proc_macro2::Group>()?;
    }
    Ok(())
}

/// The serialize side of the item's `#[serde(rename_all = "..")]`.
fn serde_rename_all(attrs: &[Attribute]) -> syn::Result<Option<LitStr>> {
    let mut rename_all = None;
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
        attr.parse_nested_meta(|meta| {
            if !meta.path.is_ident("rename_all") {
                return skip_meta(&meta);
            }
            if meta.input.peek(Token![=]) {
                rename_all = Some(meta.value()?.parse()?);
                return Ok(());
            }
            meta.parse_nested_meta(|direction| {
                let value: LitStr = direction.value()?.parse()?;
                if direction.path.is_ident("serialize") {
                    rename_all = Some(value);
                }
                Ok(())
            })
        })?;
    }
    Ok(rename_all)
}

fn docs(attrs: &[Attribute]) -> impl Iterator<Item = &Attribute> {
    attrs.iter().filter(|attr| attr.path().is_ident("doc"))
}

fn ts_attrs(attrs: &[Attribute]) -> impl Iterator<Item = &Attribute> {
    attrs.iter().filter(|attr| attr.path().is_ident("ts"))
}

/// Whether the field already sets its TypeScript type with `#[ts(type = "..")]` or
/// `#[ts(as = "..")]`.
fn has_ts_type(attrs: &[Attribute]) -> bool {
    ts_attrs(attrs).any(|attr| {
        let mut found = false;
        let _ = attr.parse_nested_meta(|meta| {
            found |= meta.path.is_ident("type") || meta.path.is_ident("as");
            skip_meta(&meta)
        });
        found
    })
}

// ---------------------------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------------------------

/// The types that serialize as a string and that the configuration can replace, by the last
/// segment of their path. Each one is a type of `laravel_typescript_transformer::replace`.
const REPLACEABLE: &[&str] = &[
    "Timestamp",
    "Zoned",
    "DateTime",
    "Date",
    "Time",
    "Span",
    "SignedDuration",
    "Decimal",
    "Uuid",
    "Ulid",
];

/// Returns `ty` with every replaceable Laravel type swapped for its placeholder, and every
/// `Json<T>` for `T`, or `None` when nothing changed.
fn substitute(ty: &Type, krate: &Path) -> Option<Type> {
    let mut ty = ty.clone();
    substitute_in(&mut ty, krate).then_some(ty)
}

fn substitute_in(ty: &mut Type, krate: &Path) -> bool {
    match ty {
        Type::Path(path) if path.qself.is_none() => {
            let mut changed = false;
            for segment in &mut path.path.segments {
                if let PathArguments::AngleBracketed(arguments) = &mut segment.arguments {
                    for argument in &mut arguments.args {
                        if let GenericArgument::Type(argument) = argument {
                            changed |= substitute_in(argument, krate);
                        }
                    }
                }
            }
            let Some(last) = path.path.segments.last() else {
                return changed;
            };
            let name = last.ident.to_string();
            if REPLACEABLE.contains(&name.as_str()) && last.arguments.is_none() {
                let ident = &last.ident;
                *ty = parse_quote!(#krate::replace::#ident);
                return true;
            }
            // A `MorphType` column serializes as the model's morph name.
            if name == "MorphType" && !last.arguments.is_none() {
                *ty = parse_quote!(::std::string::String);
                return true;
            }
            if name == "Json"
                && let PathArguments::AngleBracketed(arguments) = &last.arguments
                && arguments.args.len() == 1
                && let Some(GenericArgument::Type(inner)) = arguments.args.first()
            {
                *ty = inner.clone();
                return true;
            }
            changed
        }
        Type::Reference(reference) => substitute_in(&mut reference.elem, krate),
        Type::Slice(slice) => substitute_in(&mut slice.elem, krate),
        Type::Array(array) => substitute_in(&mut array.elem, krate),
        Type::Paren(paren) => substitute_in(&mut paren.elem, krate),
        Type::Group(group) => substitute_in(&mut group.elem, krate),
        Type::Tuple(tuple) => tuple
            .elems
            .iter_mut()
            .fold(false, |changed, elem| substitute_in(elem, krate) | changed),
        _ => false,
    }
}

/// The type arguments of the last segment of `ty`'s path.
fn type_arguments(ty: &Type) -> Vec<&Type> {
    let Type::Path(path) = ty else {
        return Vec::new();
    };
    let Some(PathArguments::AngleBracketed(arguments)) =
        path.path.segments.last().map(|segment| &segment.arguments)
    else {
        return Vec::new();
    };
    arguments
        .args
        .iter()
        .filter_map(|argument| match argument {
            GenericArgument::Type(ty) => Some(ty),
            _ => None,
        })
        .collect()
}

/// `T` when `ty` is `Option<T>`.
fn option_inner(ty: &Type) -> Option<&Type> {
    let Type::Path(path) = ty else { return None };
    let last = path.path.segments.last()?;
    if last.ident != "Option" {
        return None;
    }
    match type_arguments(ty).as_slice() {
        [inner] => Some(inner),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Registration
// ---------------------------------------------------------------------------------------------

/// The concrete type that stands for `ident` in the registry: each type parameter is
/// `ts_rs::Dummy`, as ts-rs's own `WithoutGenerics` does, and each const parameter its default.
fn concrete(ident: &Ident, generics: &Generics, krate: &Path) -> syn::Result<TokenStream2> {
    if generics.params.is_empty() {
        return Ok(quote!(#ident));
    }
    let arguments = generics
        .params
        .iter()
        .map(|param| match param {
            GenericParam::Type(_) => Ok(quote!(#krate::ts_rs::Dummy)),
            GenericParam::Lifetime(_) => Ok(quote!('static)),
            GenericParam::Const(param) => match &param.default {
                Some(default) => Ok(quote!({ #default })),
                None => Err(syn::Error::new_spanned(
                    param,
                    "`#[typescript]` registers a const generic with its default: give it one, or \
                     derive `TS` without `#[typescript]` and add a concrete type with \
                     `TypeScriptConfig::add`",
                )),
            },
        })
        .collect::<syn::Result<Vec<_>>>()?;
    Ok(quote!(#ident<#(#arguments),*>))
}

fn registration(krate: &Path, ty: &TokenStream2, kind: Kind, variants: &[String]) -> TokenStream2 {
    let kind = match kind {
        Kind::Model => quote!(Model),
        Kind::Enum => quote!(Enum),
        Kind::Struct => quote!(Struct),
    };
    quote! {
        #krate::__inventory::submit! {
            #krate::__Registration {
                module_path: ::core::module_path!(),
                kind: #krate::TypeKind::#kind,
                variants: &[#(#variants),*],
                identity: || ::core::any::type_name::<<#ty as #krate::ts_rs::TS>::WithoutGenerics>(),
                visit: |collector| collector.__root::<#ty>(),
            }
        }
    }
}

/// Makes ts-rs derive `TS` through this crate's re-export: adds the derive unless the item has
/// one, and places `attrs`, the item's `#[ts(..)]` attributes, after the derive that introduces
/// them, as a derive helper must be.
fn ts_derive(options: &Options, item_attrs: &mut Vec<Attribute>, mut attrs: Vec<Attribute>) {
    let krate = &options.krate;
    let crate_path = LitStr::new(
        &format!("{}::ts_rs", krate.to_token_stream()).replace(' ', ""),
        Span::call_site(),
    );
    let mut generated: Vec<Attribute> = vec![parse_quote!(#[ts(crate = #crate_path)])];
    if let Some(rename) = &options.rename {
        generated.push(parse_quote!(#[ts(rename = #rename)]));
    }
    if options.optional_fields {
        generated.push(parse_quote!(#[ts(optional_fields)]));
    }
    generated.append(&mut attrs);
    let position = if let Some(derive) = item_attrs.iter().position(derives_ts) {
        derive + 1
    } else {
        item_attrs.insert(0, parse_quote!(#[derive(#krate::ts_rs::TS)]));
        1
    };
    item_attrs.splice(position..position, generated);
}

/// Whether `attr` is a derive that includes `TS`.
fn derives_ts(attr: &Attribute) -> bool {
    attr.path().is_ident("derive")
        && attr
            .parse_args_with(Punctuated::<Path, Token![,]>::parse_terminated)
            .is_ok_and(|paths| {
                paths.iter().any(|path| {
                    path.segments
                        .last()
                        .is_some_and(|segment| segment.ident == "TS")
                })
            })
}

// ---------------------------------------------------------------------------------------------
// Data structs and enums
// ---------------------------------------------------------------------------------------------

/// Rewrites a field of a struct or a variant that derives `TS`: `#[typescript(..)]` becomes
/// `#[ts(..)]`, and a field of a replaceable Laravel type reads as its placeholder.
fn rewrite_field(field: &mut Field, krate: &Path) -> syn::Result<()> {
    let options = take_field_options(&mut field.attrs)?;
    if let Some(ty) = options.ty {
        field.attrs.push(parse_quote!(#[ts(type = #ty)]));
    } else if !has_ts_type(&field.attrs)
        && let Some(substituted) = substitute(&field.ty, krate)
    {
        let as_type = LitStr::new(&substituted.to_token_stream().to_string(), field.ty.span());
        field.attrs.push(parse_quote!(#[ts(as = #as_type)]));
    }
    if options.skip {
        field.attrs.push(parse_quote!(#[ts(skip)]));
    }
    Ok(())
}

fn expand_struct(options: &Options, mut item: ItemStruct) -> syn::Result<TokenStream2> {
    let krate = &options.krate;
    for field in &mut item.fields {
        rewrite_field(field, krate)?;
    }
    ts_derive(options, &mut item.attrs, Vec::new());
    let ty = concrete(&item.ident, &item.generics, krate)?;
    let registration = registration(krate, &ty, Kind::Struct, &[]);
    Ok(quote! {
        #item
        const _: () = { #registration };
    })
}

fn expand_enum(options: &Options, mut item: ItemEnum) -> syn::Result<TokenStream2> {
    let krate = &options.krate;
    let mut unit = true;
    let mut skips = false;
    for variant in &mut item.variants {
        let variant_options = take_field_options(&mut variant.attrs)?;
        if let Some(ty) = variant_options.ty {
            variant.attrs.push(parse_quote!(#[ts(type = #ty)]));
        }
        if variant_options.skip {
            variant.attrs.push(parse_quote!(#[ts(skip)]));
        }
        skips |= variant_options.skip
            || serde_field(&variant.attrs)?.skip
            || variant
                .attrs
                .iter()
                .filter(|attr| attr.path().is_ident("serde") || attr.path().is_ident("ts"))
                .any(|attr| {
                    let text = attr.to_token_stream().to_string();
                    text.contains("skip") || text.contains("other") || text.contains("untagged")
                });
        unit &= matches!(variant.fields, Fields::Unit);
        for field in &mut variant.fields {
            rewrite_field(field, krate)?;
        }
    }
    // A unit enum's variants, in the order of the union that ts-rs writes, for transformers such
    // as `NativeEnumTransformer`. Left empty when a variant may be missing from the union.
    let variants: Vec<String> = if unit && !skips {
        item.variants
            .iter()
            .map(|variant| variant.ident.to_string())
            .collect()
    } else {
        Vec::new()
    };
    // `#[morph]` serializes the enum untagged, but in an attribute that ts-rs doesn't read.
    let untagged: Vec<Attribute> = if has_attribute(&item.attrs, "morph") {
        vec![parse_quote!(#[ts(untagged)])]
    } else {
        Vec::new()
    };
    ts_derive(options, &mut item.attrs, untagged);
    let ty = concrete(&item.ident, &item.generics, krate)?;
    let registration = registration(krate, &ty, Kind::Enum, &variants);
    Ok(quote! {
        #item
        const _: () = { #registration };
    })
}

// ---------------------------------------------------------------------------------------------
// Models
// ---------------------------------------------------------------------------------------------

/// The relation attributes of laravel-rust's `#[model]`: whether each holds many models, and
/// whether `with_count` and `with_exists` accept it, which every relation but `#[morph_to]` does.
const RELATIONS: &[(&str, Cardinality, Countable)] = &[
    ("belongs_to", Cardinality::One, Countable::Yes),
    ("has_one", Cardinality::One, Countable::Yes),
    ("morph_one", Cardinality::One, Countable::Yes),
    ("has_one_through", Cardinality::One, Countable::Yes),
    ("morph_to", Cardinality::One, Countable::No),
    ("has_many", Cardinality::Many, Countable::Yes),
    ("morph_many", Cardinality::Many, Countable::Yes),
    ("has_many_through", Cardinality::Many, Countable::Yes),
    ("belongs_to_many", Cardinality::Many, Countable::Yes),
    ("morph_to_many", Cardinality::Many, Countable::Yes),
    ("morphed_by_many", Cardinality::Many, Countable::Yes),
];

#[derive(Clone, Copy)]
enum Cardinality {
    One,
    Many,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Countable {
    Yes,
    No,
}

fn relation(attrs: &[Attribute]) -> Option<(Cardinality, Countable)> {
    attrs.iter().find_map(|attr| {
        RELATIONS
            .iter()
            .find(|(name, _, _)| attr.path().is_ident(name))
            .map(|(_, cardinality, countable)| (*cardinality, *countable))
    })
}

fn expand_model(options: &Options, mut item: ItemStruct) -> syn::Result<TokenStream2> {
    let krate = &options.krate;
    if !item.generics.params.is_empty() {
        return Err(syn::Error::new_spanned(
            &item.generics,
            "a model has no generics",
        ));
    }
    let Fields::Named(fields) = &mut item.fields else {
        return Err(syn::Error::new_spanned(
            &item.ident,
            "a model has named fields",
        ));
    };

    let (shadow_fields, aggregate_fields) = model_fields(krate, fields)?;

    let ident = &item.ident;
    let shadow = format_ident!("__LaravelTypeScript{}", ident);
    let name = options
        .rename
        .clone()
        .unwrap_or_else(|| LitStr::new(&ident.to_string(), ident.span()));
    let crate_path = LitStr::new(
        &format!("{}::ts_rs", krate.to_token_stream()).replace(' ', ""),
        Span::call_site(),
    );
    let rename_all = serde_rename_all(&item.attrs)?.map(|rule| quote!(#[ts(rename_all = #rule)]));
    let optional_fields = options
        .optional_fields
        .then(|| quote!(#[ts(optional_fields)]));
    let item_docs: Vec<&Attribute> = docs(&item.attrs).collect();
    let item_ts: Vec<&Attribute> = ts_attrs(&item.attrs).collect();
    let ty = quote!(#ident);
    let registration = registration(krate, &ty, Kind::Model, &[]);
    let aggregates = aggregates_struct(
        krate,
        ident,
        &crate_path,
        rename_all.as_ref(),
        &aggregate_fields,
    );
    let delegate = delegate(
        krate,
        ident,
        &shadow,
        aggregates.as_ref().map(|(name, _)| name),
    );
    let aggregates = aggregates.map(|(_, declaration)| declaration);
    let model_item = {
        let mut item = item.clone();
        item.attrs.retain(|attr| !attr.path().is_ident("ts"));
        item
    };

    Ok(quote! {
        #model_item

        const _: () = {
            #(#item_docs)*
            #[derive(#krate::ts_rs::TS)]
            #[ts(crate = #crate_path, rename = #name)]
            #rename_all
            #optional_fields
            #(#item_ts)*
            #[allow(dead_code, non_camel_case_types)]
            struct #shadow {
                #(#shadow_fields,)*
            }

            #aggregates

            #delegate

            #registration
        };
    })
}

/// The fields of a model's TypeScript shape, and the aggregates of its relations, in a type of
/// their own that the shape intersects: a column may have an aggregate's key, which one object
/// literal couldn't hold twice.
fn model_fields(
    krate: &Path,
    fields: &mut syn::FieldsNamed,
) -> syn::Result<(Vec<TokenStream2>, Vec<TokenStream2>)> {
    let mut shadow_fields = Vec::new();
    let mut aggregate_fields = Vec::new();
    for field in &mut fields.named {
        let options = take_field_options(&mut field.attrs)?;
        let ts: Vec<Attribute> = ts_attrs(&field.attrs).cloned().collect();
        // `#[model]` doesn't know `#[ts]`: it only applies to the TypeScript shape.
        field.attrs.retain(|attr| !attr.path().is_ident("ts"));
        let serde = serde_field(&field.attrs)?;
        if options.skip || serde.skip {
            continue;
        }
        let Some(ident) = field.ident.clone() else {
            unreachable!("the fields of `Fields::Named` always have an identifier")
        };
        let docs: Vec<&Attribute> = docs(&field.attrs).collect();
        let explicit = options.ty.map(|ty| quote!(#[ts(type = #ty)]));

        if let Some((cardinality, countable)) = relation(&field.attrs) {
            shadow_fields.extend(relation_fields(
                krate,
                &ident,
                &field.ty,
                cardinality,
                explicit.as_ref(),
                &docs,
                &ts,
            )?);
            if countable == Countable::Yes {
                aggregate_fields.extend(
                    aggregates(&ident)
                        .into_iter()
                        .map(|(name, ty)| quote!(#[ts(optional)] #name: #ty)),
                );
            }
            continue;
        }

        shadow_fields.push(column_field(
            krate,
            field,
            &ident,
            &serde,
            explicit.as_ref(),
            &docs,
            &ts,
        ));
    }

    Ok((shadow_fields, aggregate_fields))
}

/// The field of the TypeScript shape for a relation field: the loaded value under the field's
/// name.
fn relation_fields(
    krate: &Path,
    ident: &Ident,
    ty: &Type,
    cardinality: Cardinality,
    explicit: Option<&TokenStream2>,
    docs: &[&Attribute],
    ts: &[Attribute],
) -> syn::Result<Vec<TokenStream2>> {
    let arguments = type_arguments(ty);
    let Some(&related) = arguments.first() else {
        return Err(syn::Error::new_spanned(
            ty,
            "a relation field's type names its related model",
        ));
    };
    let mut fields = Vec::new();
    let value = match (cardinality, option_inner(related)) {
        (_, _) if explicit.is_some() => quote! {
            #(#docs)* #explicit #[ts(optional)] #(#ts)* #ident: ::core::option::Option<()>
        },
        (Cardinality::One, Some(related)) => quote! {
            #(#docs)* #[ts(optional = nullable)] #(#ts)* #ident: ::core::option::Option<#related>
        },
        (Cardinality::One, None) => quote! {
            #(#docs)* #[ts(optional)] #(#ts)* #ident: ::core::option::Option<#related>
        },
        (Cardinality::Many, _) => {
            let element = if let Some(join) = arguments.get(1) {
                quote!(#krate::Joined<#related, #join>)
            } else {
                quote!(#related)
            };
            quote! {
                #(#docs)* #[ts(optional)] #(#ts)* #ident: ::core::option::Option<::std::vec::Vec<#element>>
            }
        }
    };
    fields.push(value);
    Ok(fields)
}

/// The struct of a model's relation aggregates, `__LaravelTypeScript<Model>Aggregates`, with its
/// name, or `None` when the model has none.
fn aggregates_struct(
    krate: &Path,
    model: &Ident,
    crate_path: &LitStr,
    rename_all: Option<&TokenStream2>,
    fields: &[TokenStream2],
) -> Option<(Ident, TokenStream2)> {
    if fields.is_empty() {
        return None;
    }
    let name = format_ident!("__LaravelTypeScript{}Aggregates", model);
    let declaration = quote! {
        #[derive(#krate::ts_rs::TS)]
        #[ts(crate = #crate_path)]
        #rename_all
        #[allow(dead_code, non_camel_case_types)]
        struct #name {
            #(#fields,)*
        }
    };
    Some((name, declaration))
}

/// The aggregates that laravel-rust serializes beside a relation that `with_count` and
/// `with_exists` accept: `<relation>_count` and `<relation>_exists`, with their types.
fn aggregates(relation: &Ident) -> [(Ident, TokenStream2); 2] {
    [
        (
            format_ident!("{}_count", relation),
            quote!(::core::option::Option<u32>),
        ),
        (
            format_ident!("{}_exists", relation),
            quote!(::core::option::Option<bool>),
        ),
    ]
}

/// `impl TS for Model` that answers as the model's TypeScript shape, `shadow`, intersected with
/// its relations' `aggregates` when it has any: `{ .. } & ({ .. })`, parenthesized so that ts-rs
/// doesn't merge the two literals when it inlines the model.
fn delegate(
    krate: &Path,
    ident: &Ident,
    shadow: &Ident,
    aggregates: Option<&Ident>,
) -> TokenStream2 {
    let ts = quote!(#krate::ts_rs::TS);
    let (inline, inline_flattened, decl, decl_concrete, visit_aggregates) = match aggregates {
        Some(aggregates) => (
            quote!(::std::format!(
                "{} & ({})",
                <#shadow as #ts>::inline(cfg),
                <#aggregates as #ts>::inline(cfg)
            )),
            quote!(::std::format!(
                "{} & ({})",
                <#shadow as #ts>::inline_flattened(cfg),
                <#aggregates as #ts>::inline(cfg)
            )),
            quote!(::std::format!(
                "type {} = {};",
                <#shadow as #ts>::name(cfg),
                <Self as #ts>::inline(cfg)
            )),
            quote!(<Self as #ts>::decl(cfg)),
            quote!(<#aggregates as #ts>::visit_dependencies(visitor);),
        ),
        None => (
            quote!(<#shadow as #ts>::inline(cfg)),
            quote!(<#shadow as #ts>::inline_flattened(cfg)),
            quote!(<#shadow as #ts>::decl(cfg)),
            quote!(<#shadow as #ts>::decl_concrete(cfg)),
            quote!(),
        ),
    };
    quote! {
        impl #krate::ts_rs::TS for #ident {
            type WithoutGenerics = Self;
            type OptionInnerType = Self;

            fn docs() -> ::core::option::Option<::std::string::String> {
                <#shadow as #krate::ts_rs::TS>::docs()
            }

            fn ident(cfg: &#krate::ts_rs::Config) -> ::std::string::String {
                <#shadow as #krate::ts_rs::TS>::ident(cfg)
            }

            fn decl(cfg: &#krate::ts_rs::Config) -> ::std::string::String {
                #decl
            }

            fn decl_concrete(cfg: &#krate::ts_rs::Config) -> ::std::string::String {
                #decl_concrete
            }

            fn name(cfg: &#krate::ts_rs::Config) -> ::std::string::String {
                <#shadow as #krate::ts_rs::TS>::name(cfg)
            }

            fn inline(cfg: &#krate::ts_rs::Config) -> ::std::string::String {
                #inline
            }

            fn inline_flattened(cfg: &#krate::ts_rs::Config) -> ::std::string::String {
                #inline_flattened
            }

            fn visit_dependencies(visitor: &mut impl #krate::ts_rs::TypeVisitor)
            where
                Self: 'static,
            {
                <#shadow as #krate::ts_rs::TS>::visit_dependencies(visitor);
                #visit_aggregates
            }

            fn visit_generics(visitor: &mut impl #krate::ts_rs::TypeVisitor)
            where
                Self: 'static,
            {
                <#shadow as #krate::ts_rs::TS>::visit_generics(visitor);
            }

            fn output_path() -> ::core::option::Option<::std::path::PathBuf> {
                <#shadow as #krate::ts_rs::TS>::output_path()
            }
        }
    }
}

/// The field of the TypeScript shape for a column field.
fn column_field(
    krate: &Path,
    field: &Field,
    ident: &Ident,
    serde: &SerdeField,
    explicit: Option<&TokenStream2>,
    docs: &[&Attribute],
    ts: &[Attribute],
) -> TokenStream2 {
    let mut ty = substitute(&field.ty, krate).unwrap_or_else(|| field.ty.clone());
    let mut attrs: Vec<TokenStream2> = Vec::new();
    if let Some(rename) = &serde.rename {
        attrs.push(quote!(#[ts(rename = #rename)]));
    }
    if serde.flatten {
        attrs.push(quote!(#[ts(flatten)]));
    }
    if let Some(predicate) = &serde.skip_if {
        // A field that serde may leave out is optional. An `Option` left out only when it's
        // `None` is never `null`.
        if option_inner(&ty).is_some() && predicate == "Option::is_none" {
            attrs.push(quote!(#[ts(optional)]));
        } else if option_inner(&ty).is_some() {
            attrs.push(quote!(#[ts(optional = nullable)]));
        } else {
            ty = parse_quote!(::core::option::Option<#ty>);
            attrs.push(quote!(#[ts(optional)]));
        }
    }
    quote! {
        #(#docs)*
        #explicit
        #(#attrs)*
        #(#ts)*
        #ident: #ty
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn substituted(ty: &str) -> Option<String> {
        let ty: Type = syn::parse_str(ty).unwrap();
        substitute(&ty, &parse_quote!(::krate))
            .map(|ty| ty.to_token_stream().to_string().replace(' ', ""))
    }

    #[test]
    fn replaceable_types_become_placeholders() {
        assert_eq!(
            substituted("Timestamp").as_deref(),
            Some("::krate::replace::Timestamp")
        );
        assert_eq!(
            substituted("Option<laravel::time::civil::Date>").as_deref(),
            Some("Option<::krate::replace::Date>")
        );
        assert_eq!(
            substituted("Vec<(Uuid, Decimal)>").as_deref(),
            Some("Vec<(::krate::replace::Uuid,::krate::replace::Decimal)>")
        );
    }

    #[test]
    fn json_columns_read_as_their_value_and_morph_types_as_strings() {
        assert_eq!(substituted("Json<Settings>").as_deref(), Some("Settings"));
        assert_eq!(
            substituted("Option<db::Json<Vec<Timestamp>>>").as_deref(),
            Some("Option<Vec<::krate::replace::Timestamp>>")
        );
        assert_eq!(
            substituted("MorphType<Commentable>").as_deref(),
            Some("::std::string::String")
        );
    }

    #[test]
    fn other_types_are_left_alone() {
        assert_eq!(substituted("Vec<Option<String>>"), None);
        assert_eq!(substituted("Timestamp<Utc>"), None);
    }

    #[test]
    fn typescript_below_model_is_an_error() {
        let item: ItemStruct = parse_quote! {
            #[serde(crate = "::laravel::model::__serde")]
            struct Post { id: i64 }
        };
        let error = expand(
            &Options::parse.parse2(TokenStream2::new()).unwrap(),
            Item::Struct(item),
        )
        .unwrap_err();
        assert!(error.to_string().contains("above `#[model]`"));
    }
}
