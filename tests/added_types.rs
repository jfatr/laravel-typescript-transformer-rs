//! A type added by hand that ts-rs can't declare fails with an error.

use laravel_typescript_transformer::{TypeScriptConfig, TypeScriptTransformer};

#[test]
fn adding_a_type_without_a_declaration_fails() {
    let result = std::panic::catch_unwind(|| {
        TypeScriptTransformer::new(
            TypeScriptConfig::default()
                .auto_discover_types(["added_types::nothing"])
                .add::<String>(),
        )
        .render()
        .map_err(|error| error.to_string())
    });
    assert!(
        matches!(result, Ok(Err(_))),
        "expected a laravel::Error, got a panic or a success"
    );
}
