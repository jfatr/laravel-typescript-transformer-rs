//! A replacement swaps a type reference in the true branch of a conditional type too.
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
            pub amount: Money,
            #[typescript(type = "Money extends object ? Money : never")]
            pub total: Money,
        }
    }
}

#[test]
fn a_replacement_reaches_the_branches_of_a_conditional_type() {
    let rendered = TypeScriptTransformer::new(
        TypeScriptConfig::default()
            .auto_discover_types(["replacement_conditional_types::app::data"])
            .replace("Money", "string"),
    )
    .render()
    .unwrap();
    assert!(
        rendered.contains("total: string extends object ? string : never"),
        "{rendered}"
    );
}
