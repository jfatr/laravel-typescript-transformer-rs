//! `#[typescript]` on a type that derives `TS` itself compiles without the derive-helper lint.
#![deny(legacy_derive_helpers)]
#![allow(dead_code)]

use laravel_typescript_transformer::{TypeScriptConfig, TypeScriptTransformer, ts_rs};

mod app {
    pub mod data {
        use laravel_typescript_transformer::{ts_rs, typescript};

        #[typescript]
        #[derive(ts_rs::TS, serde::Serialize)]
        pub struct Tagged {
            pub name: String,
        }
    }
}

#[test]
fn a_type_that_derives_ts_is_collected() {
    let _ = ts_rs::Config::new();
    let rendered = TypeScriptTransformer::new(
        TypeScriptConfig::default().auto_discover_types(["derives_ts::app::data"]),
    )
    .render()
    .unwrap();
    assert!(
        rendered.contains("export type Tagged = { name: string, };"),
        "{rendered}"
    );
}
