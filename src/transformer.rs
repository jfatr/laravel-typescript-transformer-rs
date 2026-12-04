//! Transformers, which decide the TypeScript declaration of a collected type.

use std::fmt;

/// What `#[typescript]` marked: a model, an enum, or another struct. A type that no
/// `#[typescript]` marked, found as a dependency or added with
/// [`TypeScriptConfig::add`](crate::TypeScriptConfig::add), is [`TypeKind::Other`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TypeKind {
    /// A laravel-rust `#[model]` struct.
    Model,
    /// An enum, such as a `laravel::Enum` column.
    Enum,
    /// Any other struct, such as a request's data or a `#[join_row]`.
    Struct,
    /// A type that `#[typescript]` didn't mark.
    Other,
}

/// A collected type, as a [`Transformer`] sees it.
#[derive(Clone, Debug)]
pub struct TypeDefinition {
    /// The TypeScript name, such as `Post`.
    pub name: String,
    /// The Rust type, as [`std::any::type_name`] writes it.
    pub rust_name: &'static str,
    /// What `#[typescript]` marked.
    pub kind: TypeKind,
    /// The module that declared the type with `#[typescript]`, if it did.
    pub module_path: Option<&'static str>,
    /// The declaration that ts-rs wrote, with the configured replacements applied, such as
    /// `type Status = "draft" | "published";`, without `export`.
    pub declaration: String,
    /// For an enum whose variants are all units, each variant's Rust name, in the order of the
    /// union in [`declaration`](Self::declaration). Empty otherwise.
    pub variants: &'static [&'static str],
}

impl TypeDefinition {
    /// For an enum whose variants are all units, each variant's Rust name with its serialized
    /// value, read from the union in the declaration. `None` for any other type.
    #[must_use]
    pub fn unit_variants(&self) -> Option<Vec<(&'static str, String)>> {
        if self.variants.is_empty() {
            return None;
        }
        let body = self
            .declaration
            .split_once('=')?
            .1
            .trim()
            .strip_suffix(';')?;
        let values = string_literals(body)?;
        if values.len() != self.variants.len() {
            return None;
        }
        Some(
            self.variants
                .iter()
                .zip(values)
                .map(|(variant, value)| (*variant, value.to_owned()))
                .collect(),
        )
    }
}

/// The contents of the string literals of a union such as `"a" | "b | c"`, as written between
/// the quotes. `None` when the union has another member.
fn string_literals(union: &str) -> Option<Vec<&str>> {
    let mut values = Vec::new();
    let mut rest = union.trim_start();
    loop {
        let literal = rest.strip_prefix('"')?;
        let mut escaped = false;
        let end = literal.char_indices().find_map(|(index, character)| {
            let closes = character == '"' && !escaped;
            escaped = character == '\\' && !escaped;
            closes.then_some(index)
        })?;
        values.push(&literal[..end]);
        rest = literal[end + 1..].trim_start();
        if rest.is_empty() {
            return Some(values);
        }
        rest = rest.strip_prefix('|')?.trim_start();
    }
}

/// Decides the declaration of collected types, like a transformer of the PHP package.
///
/// The configured transformers run in order for each type, and the first one that returns a
/// declaration wins. A type that none transforms keeps the declaration that ts-rs wrote.
///
/// ```
/// use laravel_typescript_transformer::{Transformer, TypeDefinition};
///
/// /// Declares every `*Id` newtype as a branded string.
/// #[derive(Debug)]
/// struct BrandedIds;
///
/// impl Transformer for BrandedIds {
///     fn transform(&self, ty: &TypeDefinition) -> Option<String> {
///         ty.name
///             .ends_with("Id")
///             .then(|| format!("type {} = string & {{ readonly __brand: \"{}\" }};", ty.name, ty.name))
///     }
/// }
/// ```
pub trait Transformer: fmt::Debug + Send + Sync + 'static {
    /// Returns the declaration of `ty`, such as `type Post = { .. };`, without `export`, or
    /// `None` to leave the type to the next transformer.
    fn transform(&self, ty: &TypeDefinition) -> Option<String>;
}

/// Declares an enum whose variants are all units as a TypeScript `enum` instead of a union of
/// strings, as the PHP package's `transform_to_native_enums` does.
///
/// [`TypeScriptConfig::native_enums`](crate::TypeScriptConfig::native_enums) adds it.
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeEnumTransformer;

impl Transformer for NativeEnumTransformer {
    fn transform(&self, ty: &TypeDefinition) -> Option<String> {
        let variants = ty.unit_variants()?;
        let members: Vec<String> = variants
            .iter()
            .map(|(variant, value)| format!("{variant} = \"{value}\""))
            .collect();
        Some(format!("enum {} {{ {} }}", ty.name, members.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::string_literals;

    #[test]
    fn reads_the_literals_of_a_union() {
        assert_eq!(
            string_literals(r#""read | write" | "say \"hi\"" | "none""#),
            Some(vec!["read | write", r#"say \"hi\""#, "none"])
        );
        assert_eq!(string_literals(r#""a" | number"#), None);
    }
}
