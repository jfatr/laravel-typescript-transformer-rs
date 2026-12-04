//! Placeholders for the Laravel types that serialize as strings, such as `Timestamp`.
//!
//! `#[typescript]` reads a field of one of these types as its placeholder here. The
//! placeholder's TypeScript name is a reserved identifier that the transformer swaps for the
//! type's replacement from [`TypeScriptConfig::replace`](crate::TypeScriptConfig::replace),
//! `string` by default. Use them yourself in `#[ts(as = "..")]` on a type that ts-rs derives
//! outside `#[typescript]`.

use ts_rs::{Config, TS};

/// The prefix of the reserved identifiers that stand for a replaceable type in ts-rs's output.
pub(crate) const PLACEHOLDER_PREFIX: &str = "__LaravelTypeScriptReplace_";

/// The placeholder identifier of the replaceable type `name`.
pub(crate) fn placeholder(name: &str) -> String {
    format!("{PLACEHOLDER_PREFIX}{name}")
}

macro_rules! placeholders {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => {
        $(
            $(#[$doc])*
            #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
            pub struct $name;

            impl TS for $name {
                type WithoutGenerics = Self;
                type OptionInnerType = Self;

                fn name(_: &Config) -> String {
                    placeholder(stringify!($name))
                }

                fn inline(cfg: &Config) -> String {
                    Self::name(cfg)
                }
            }
        )*

        /// The names of the replaceable types, which `TypeScriptConfig::replace` takes.
        pub(crate) const NAMES: &[&str] = &[$(stringify!($name)),*];
    };
}

placeholders! {
    /// `laravel::time::Timestamp` (`jiff::Timestamp`), an RFC 3339 string.
    Timestamp,
    /// `jiff::Zoned`, an RFC 9557 string.
    Zoned,
    /// `laravel::time::civil::DateTime`, an ISO 8601 string.
    DateTime,
    /// `laravel::time::civil::Date`, an ISO 8601 date.
    Date,
    /// `laravel::time::civil::Time`, an ISO 8601 time.
    Time,
    /// `laravel::time::Span`, an ISO 8601 duration.
    Span,
    /// `laravel::time::SignedDuration`, an ISO 8601 duration.
    SignedDuration,
    /// `laravel::numeric::Decimal`, a decimal string.
    Decimal,
    /// `laravel::str::Uuid`.
    Uuid,
    /// `laravel::str::Ulid`.
    Ulid,
}
