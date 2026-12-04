//! Snapshots of the TypeScript of data structs and enums, and of the configuration.
#![allow(dead_code)]

use laravel_typescript_transformer::{
    Transformer, TypeDefinition, TypeKind, TypeScriptConfig, TypeScriptTransformer, Writer, ts_rs,
};

mod app {
    pub mod data {
        use std::collections::BTreeMap;

        use laravel::time::Timestamp;
        use laravel_typescript_transformer::typescript;

        /// A page of results.
        #[typescript]
        #[derive(serde::Serialize)]
        pub struct Page<T> {
            pub data: Vec<T>,
            pub total: u64,
            pub next_cursor: Option<String>,
        }

        #[typescript]
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        pub struct PostData {
            pub post_id: i64,
            pub title: String,
            pub tags: Vec<String>,
            pub meta: BTreeMap<String, f64>,
            pub published_at: Option<Timestamp>,
            pub history: Vec<Timestamp>,
            #[serde(rename = "kind")]
            pub post_kind: Kind,
            #[typescript(type = "Record<string, unknown>")]
            pub extra: String,
            #[typescript(skip)]
            pub secret: String,
            pub author: Author,
            pub page: Page<Author>,
        }

        /// An author, collected as a dependency of `PostData`.
        #[derive(ts_rs_alias::TS, serde::Serialize)]
        #[ts(crate = "laravel_typescript_transformer::ts_rs")]
        pub struct Author {
            pub name: String,
        }

        // `#[typescript]` re-exports ts-rs for types that derive it themselves.
        mod ts_rs_alias {
            pub use laravel_typescript_transformer::ts_rs::TS;
        }

        #[typescript]
        #[derive(serde::Serialize)]
        #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
        pub enum Kind {
            Article,
            ShortNote,
        }

        #[typescript]
        #[derive(serde::Serialize)]
        #[serde(tag = "type", rename_all = "snake_case")]
        pub enum Event {
            Created { at: Timestamp },
            Renamed { from: String, to: String },
            Deleted,
        }

        #[typescript]
        #[derive(serde::Serialize)]
        #[serde(untagged)]
        pub enum Id {
            Number(i64),
            Text(String),
        }

        #[typescript]
        #[derive(Debug, serde::Serialize, laravel::Newtype)]
        pub struct Email(pub String);

        #[typescript(optional_fields)]
        #[derive(serde::Serialize)]
        pub struct Filters {
            pub search: Option<String>,
            pub page: Option<u32>,
        }

        #[typescript(rename = "Point")]
        #[derive(serde::Serialize)]
        pub struct Coordinates(pub f64, pub f64);

        /// A const generic registers with its default.
        #[typescript]
        #[derive(Debug)]
        pub struct Bits<const N: usize = 2> {
            pub values: [bool; N],
        }
    }

    pub mod conflict {
        pub mod one {
            #[laravel_typescript_transformer::typescript(rename = "Same")]
            pub struct First {
                pub a: String,
            }
        }

        pub mod two {
            #[laravel_typescript_transformer::typescript(rename = "Same")]
            pub struct Second {
                pub b: String,
            }
        }
    }
}

/// A type from "another crate" that only derives `TS`.
#[derive(ts_rs::TS)]
#[ts(crate = "laravel_typescript_transformer::ts_rs")]
struct Money {
    cents: i64,
    currency: String,
}

fn config() -> TypeScriptConfig {
    TypeScriptConfig::default().auto_discover_types(["data::app::data"])
}

fn render(config: TypeScriptConfig) -> String {
    TypeScriptTransformer::new(config).render().unwrap()
}

#[test]
fn data_structs_and_enums() {
    insta::assert_snapshot!(render(config()));
}

#[test]
fn native_enums() {
    insta::assert_snapshot!(render(config().native_enums(true)));
}

#[test]
fn namespace_writer() {
    insta::assert_snapshot!(render(
        config().writer(Writer::Namespace("App.Data".to_owned()))
    ));
}

#[test]
fn added_types_and_type_replacements() {
    let rendered = render(
        TypeScriptConfig::default()
            .auto_discover_types(["data::nothing"])
            .add::<Money>()
            .replace("Author", "string"),
    );
    insta::assert_snapshot!(rendered);
}

#[test]
fn replacing_a_collected_type_drops_its_declaration() {
    let rendered = render(config().replace("Author", "{ name: string }"));
    assert!(!rendered.contains("export type Author"), "{rendered}");
    assert!(rendered.contains("author: { name: string }"), "{rendered}");
    assert!(rendered.contains("export type Page<T>"), "{rendered}");
}

#[derive(Debug)]
struct BrandedEmails;

impl Transformer for BrandedEmails {
    fn transform(&self, ty: &TypeDefinition) -> Option<String> {
        (ty.name == "Email")
            .then(|| "type Email = string & { readonly __brand: \"Email\" };".to_owned())
    }
}

/// Declares every type as the string of its kind, to show what transformers see.
#[derive(Debug)]
struct Kinds;

impl Transformer for Kinds {
    fn transform(&self, ty: &TypeDefinition) -> Option<String> {
        let kind = match ty.kind {
            TypeKind::Model => "model",
            TypeKind::Enum => "enum",
            TypeKind::Struct => "struct",
            TypeKind::Other => "other",
        };
        Some(format!(
            "type {} = \"{kind}\"; // {}",
            ty.name,
            ty.module_path.unwrap_or("-")
        ))
    }
}

#[test]
fn transformers_run_in_order_before_native_enums() {
    let rendered = render(config().transformer(BrandedEmails).native_enums(true));
    assert!(
        rendered.contains("export type Email = string & { readonly __brand: \"Email\" };"),
        "{rendered}"
    );
    assert!(
        rendered.contains("export enum Kind { Article = \"ARTICLE\", ShortNote = \"SHORT_NOTE\" }"),
        "{rendered}"
    );

    insta::assert_snapshot!(render(config().transformer(Kinds)));
}

#[test]
fn two_types_with_one_name_fail() {
    let error = TypeScriptTransformer::new(
        TypeScriptConfig::default().auto_discover_types(["data::app::conflict"]),
    )
    .render()
    .unwrap_err();
    let message = error.to_string();
    assert!(
        message.contains("are both named `Same` in TypeScript"),
        "{message}"
    );
}

#[test]
fn discovery_matches_whole_module_segments() {
    let rendered = render(TypeScriptConfig::default().auto_discover_types(["data::app::dat"]));
    assert_eq!(
        rendered,
        format!("{}\n", laravel_typescript_transformer::HEADER)
    );
}

#[cfg(unix)]
#[test]
fn a_failed_write_keeps_the_previous_file() {
    use std::os::unix::fs::PermissionsExt;

    let directory = std::env::temp_dir().join(format!("ltt-atomic-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("generated.d.ts");
    std::fs::write(&path, "previous").unwrap();
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o555)).unwrap();
    // A privileged user, such as root in a container, writes into a read-only directory anyway.
    if std::fs::File::create(directory.join("probe")).is_ok() {
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::remove_dir_all(&directory).unwrap();
        eprintln!("skipped: a read-only directory doesn't stop this user from writing");
        return;
    }

    let written = TypeScriptTransformer::new(config()).write_to(&path);

    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o755)).unwrap();
    let previous = std::fs::read_to_string(&path).unwrap();
    let leftovers = std::fs::read_dir(&directory).unwrap().count();
    std::fs::remove_dir_all(&directory).unwrap();
    assert!(written.is_err());
    assert_eq!(previous, "previous");
    assert_eq!(leftovers, 1);
}
