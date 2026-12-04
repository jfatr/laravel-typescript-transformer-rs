//! TypeScript types for a [laravel-rust](https://docs.rs/laravel-rust) application's models,
//! enums and data structs, ported from
//! [`spatie/laravel-typescript-transformer`](https://github.com/spatie/laravel-typescript-transformer).
//!
//! Mark a type with [`#[typescript]`](macro@typescript), register
//! [`TypeScriptTransformerServiceProvider`], and run `typescript:transform`, which writes every
//! marked type, and the types they use, to one TypeScript file. The types come from
//! [ts-rs](https://docs.rs/ts-rs), which reads serde's attributes; this crate adds laravel-rust's
//! models, relations and column types, the configuration and the command.
//!
//! ```ignore
//! use laravel::model::{BelongsTo, HasMany, model};
//! use laravel::time::Timestamp;
//! use laravel_typescript_transformer::typescript;
//!
//! #[typescript]
//! #[derive(serde::Serialize, serde::Deserialize, laravel::Enum)]
//! #[serde(rename_all = "snake_case")]
//! pub enum Status { Draft, Published }
//!
//! #[typescript]
//! #[model]
//! pub struct Post {
//!     pub id: i64,
//!     pub title: String,
//!     pub status: Status,
//!     pub published_at: Option<Timestamp>,
//!     #[belongs_to]
//!     pub user: BelongsTo<User>,
//!     #[has_many]
//!     pub comments: HasMany<Comment>,
//! }
//! ```
//!
//! ```ts
//! export type Post = { id: number, title: string, status: Status, published_at: string | null,
//!     user?: User, comments?: Array<Comment>, } & ({ user_count?: number,
//!     user_exists?: boolean, comments_count?: number, comments_exists?: boolean, });
//! export type Status = "draft" | "published";
//! ```

mod command;
mod config;
mod joined;
mod provider;
mod registry;
pub mod replace;
mod transform;
mod transformer;

pub use crate::command::TransformCommand;
pub use crate::config::{DEFAULT_OUTPUT_FILE, TypeScriptConfig, Writer};
pub use crate::joined::Joined;
pub use crate::provider::TypeScriptTransformerServiceProvider;
#[doc(hidden)]
pub use crate::registry::{__Registration, Collector};
pub use crate::transform::{HEADER, TransformedType, TypeScriptTransformer, Written};
pub use crate::transformer::{NativeEnumTransformer, Transformer, TypeDefinition, TypeKind};
#[doc(hidden)]
pub use inventory as __inventory;
/// The ts-rs crate that `#[typescript]` derives `TS` with, for `#[ts(..)]` attributes and
/// [`TypeScriptConfig::add`].
pub use ts_rs;

/// Marks a struct or an enum for the generated TypeScript file, as the PHP package's
/// `#[TypeScript]` attribute does.
///
/// - On a laravel-rust `#[model]`, write it **above** `#[model]`. The TypeScript type has the
///   model's serialized fields: each column, with its serde `rename`, `skip` and
///   `skip_serializing_if`, and each relation as an optional field, as the model serializes it
///   once loaded. A relation that `with_count` accepts, every one but `#[morph_to]`, also gets
///   its optional `<relation>_count` and `<relation>_exists`, in a second object that the
///   model's type intersects.
/// - On any other struct or enum, including a `laravel::Enum`, a `laravel::Newtype`, a
///   `#[join_row]` or a `#[morph]` enum (again, above their attribute), it derives
///   `ts_rs::TS`, which reads serde's attributes (`rename_all`, `tag`, `untagged`, ...) and
///   `#[ts(..)]` attributes.
///
/// In both, a field of a Laravel type that serializes as a string, such as `Timestamp`,
/// `Decimal` or `Uuid`, takes its [replacement](TypeScriptConfig::replace), and `Json<T>` reads
/// as `T`. The types the marked type uses must implement `ts_rs::TS`: mark them too.
///
/// | Option | On | Does |
/// | --- | --- | --- |
/// | `rename = "Name"` | the item | names the TypeScript type |
/// | `optional_fields` | the item | writes `field?: T` instead of `field: T \| null` |
/// | `crate = "path"` | the item | the path of this crate, when it's renamed |
/// | `type = "string"` | a field | sets the field's TypeScript type |
/// | `skip` | a field | leaves the field out |
pub use laravel_typescript_transformer_macros::typescript;
