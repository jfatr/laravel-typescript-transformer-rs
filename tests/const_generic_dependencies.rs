//! A const generic type used with two const arguments is one TypeScript name with two shapes:
//! collecting both is an error that says how to resolve it, and `#[ts(inline)]` declares the
//! other one in place.
#![allow(dead_code)]

use laravel_typescript_transformer::{TypeScriptConfig, TypeScriptTransformer};

mod app {
    pub mod conflict {
        use laravel_typescript_transformer::typescript;

        #[typescript]
        pub struct Bits<const N: usize = 2> {
            pub values: [bool; N],
        }

        #[typescript]
        pub struct Flags {
            pub bits: Bits<3>,
        }
    }

    pub mod inline {
        use laravel_typescript_transformer::typescript;

        #[typescript]
        pub struct Mask<const N: usize = 2> {
            pub values: [bool; N],
        }

        #[typescript]
        pub struct Options {
            #[ts(inline)]
            pub mask: Mask<3>,
        }
    }
}

#[test]
fn two_const_arguments_fail_with_advice() {
    let error = TypeScriptTransformer::new(
        TypeScriptConfig::default()
            .auto_discover_types(["const_generic_dependencies::app::conflict"]),
    )
    .render()
    .unwrap_err()
    .to_string();
    assert!(
        error.contains("are one TypeScript type `Bits` with different const arguments"),
        "{error}"
    );
    assert!(error.contains("#[ts(inline)]"), "{error}");
}

#[test]
fn an_inlined_const_argument_is_declared_in_place() {
    let rendered = TypeScriptTransformer::new(
        TypeScriptConfig::default()
            .auto_discover_types(["const_generic_dependencies::app::inline"]),
    )
    .render()
    .unwrap();
    assert!(
        rendered.contains("mask: { values: [boolean, boolean, boolean], }"),
        "{rendered}"
    );
    assert!(
        rendered.contains("export type Mask = { values: [boolean, boolean], };"),
        "{rendered}"
    );
}
