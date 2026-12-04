//! A native enum keeps a serialized value that contains the union separator.
#![allow(dead_code)]

use laravel_typescript_transformer::{TypeScriptConfig, TypeScriptTransformer};

mod app {
    pub mod enums {
        use laravel_typescript_transformer::typescript;

        #[typescript]
        #[derive(serde::Serialize)]
        pub enum Access {
            #[serde(rename = "read | write")]
            ReadWrite,
            #[serde(rename = "none")]
            Nothing,
        }
    }
}

#[test]
fn a_value_with_the_union_separator_stays_a_native_enum() {
    let rendered = TypeScriptTransformer::new(
        TypeScriptConfig::default()
            .auto_discover_types(["native_enum_values::app::enums"])
            .native_enums(true),
    )
    .render()
    .unwrap();
    assert!(
        rendered
            .contains("export enum Access { ReadWrite = \"read | write\", Nothing = \"none\" }"),
        "{rendered}"
    );
}
