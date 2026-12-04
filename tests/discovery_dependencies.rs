//! A marked type keeps what `#[typescript]` registered when another module's type uses it.
#![allow(dead_code)]

use laravel_typescript_transformer::{TypeScriptConfig, TypeScriptTransformer};

mod app {
    pub mod enums {
        use laravel_typescript_transformer::typescript;

        #[typescript]
        #[derive(serde::Serialize)]
        #[serde(rename_all = "snake_case")]
        pub enum Status {
            Draft,
            Published,
        }
    }

    pub mod data {
        use laravel_typescript_transformer::typescript;

        #[typescript]
        #[derive(serde::Serialize)]
        pub struct PostData {
            pub status: super::enums::Status,
        }
    }
}

fn render(modules: &[&str]) -> String {
    TypeScriptTransformer::new(
        TypeScriptConfig::default()
            .auto_discover_types(modules.iter().copied())
            .native_enums(true),
    )
    .render()
    .unwrap()
}

#[test]
fn a_marked_dependency_outside_the_discovered_modules_keeps_its_kind() {
    let everything = render(&["discovery_dependencies::app"]);
    let filtered = render(&["discovery_dependencies::app::data"]);
    let expected = "export enum Status { Draft = \"draft\", Published = \"published\" }";
    assert!(everything.contains(expected), "{everything}");
    assert!(filtered.contains(expected), "{filtered}");
}
