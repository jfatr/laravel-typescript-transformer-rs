//! Since laravel-rust 0.4, `laravel::str::Ulid` is a type of its own that serializes as a
//! lowercase string. A model keyed by it, or with a `Ulid` column, still reads it as `string`, and
//! the `Ulid` replacement still applies to it.
#![allow(dead_code)]

use laravel_typescript_transformer::{TypeScriptConfig, TypeScriptTransformer};

mod app {
    pub mod models {
        use laravel::model::model;
        use laravel::str::Ulid;
        use laravel_typescript_transformer::typescript;

        #[typescript]
        #[model]
        pub struct Order {
            pub id: Ulid,
            pub parent_id: Option<Ulid>,
        }
    }
}

fn render(config: TypeScriptConfig) -> String {
    TypeScriptTransformer::new(config.auto_discover_types(["ulid_keys::app::models"]))
        .render()
        .unwrap()
}

#[test]
fn ulid_columns_are_strings() {
    let rendered = render(TypeScriptConfig::default());
    assert!(
        rendered.contains("export type Order = { id: string, parent_id: string | null, };"),
        "{rendered}"
    );
}

#[test]
fn ulid_columns_take_the_ulid_replacement() {
    let rendered = render(TypeScriptConfig::default().replace("Ulid", "`${string}`"));
    assert!(
        rendered
            .contains("export type Order = { id: `${string}`, parent_id: `${string}` | null, };"),
        "{rendered}"
    );
}
