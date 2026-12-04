//! A replacement swaps type references, never the property keys that share their name.
#![allow(dead_code)]

use laravel_typescript_transformer::{TypeScriptConfig, TypeScriptTransformer};

mod app {
    pub mod data {
        use laravel_typescript_transformer::typescript;

        #[typescript]
        #[derive(serde::Serialize)]
        pub struct Money {
            pub cents: i64,
        }

        #[typescript]
        #[derive(serde::Serialize)]
        pub struct Invoice {
            #[serde(rename = "Money")]
            pub amount: Money,
        }
    }
}

#[test]
fn a_replacement_keeps_a_property_key_with_the_same_name() {
    let rendered = TypeScriptTransformer::new(
        TypeScriptConfig::default()
            .auto_discover_types(["replacement_property_keys::app::data"])
            .replace("Money", "{ cents: number }"),
    )
    .render()
    .unwrap();
    assert!(
        rendered.contains("export type Invoice = { Money: { cents: number }, };"),
        "{rendered}"
    );
}
