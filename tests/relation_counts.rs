//! A to-one relation counted with `with_count` serializes its `<relation>_count` too.
#![allow(dead_code)]

use laravel_typescript_transformer::{TypeScriptConfig, TypeScriptTransformer};

mod app {
    pub mod models {
        use laravel::model::{BelongsTo, HasOne, model};
        use laravel_typescript_transformer::typescript;

        #[typescript]
        #[model]
        pub struct User {
            pub id: i64,
            #[has_one]
            pub profile: HasOne<Profile>,
        }

        #[typescript]
        #[model]
        pub struct Profile {
            pub id: i64,
            pub user_id: i64,
            #[belongs_to]
            pub user: BelongsTo<User>,
        }
    }
}

#[test]
fn to_one_relations_have_an_optional_count() {
    let rendered = TypeScriptTransformer::new(
        TypeScriptConfig::default().auto_discover_types(["relation_counts::app::models"]),
    )
    .render()
    .unwrap();
    assert!(rendered.contains("profile_count?: number"), "{rendered}");
    assert!(rendered.contains("user_count?: number"), "{rendered}");
}
