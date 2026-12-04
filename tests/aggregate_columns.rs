//! A model column named like a relation aggregate compiles, and its type keeps the column in
//! the model's object and the aggregate in the intersected aggregates' object.
#![allow(dead_code)]

use laravel_typescript_transformer::{TypeScriptConfig, TypeScriptTransformer};

mod app {
    pub mod models {
        use laravel::model::{HasMany, model};
        use laravel_typescript_transformer::typescript;

        #[typescript]
        #[model]
        pub struct User {
            pub id: i64,
            pub posts_exists: bool,
            #[has_many]
            pub posts: HasMany<Post>,
        }

        #[typescript]
        #[model]
        pub struct Post {
            pub id: i64,
            pub user_id: i64,
        }
    }
}

#[test]
fn a_column_named_like_an_aggregate_is_in_the_model_object() {
    let rendered = TypeScriptTransformer::new(
        TypeScriptConfig::default().auto_discover_types(["aggregate_columns::app::models"]),
    )
    .render()
    .unwrap();
    assert!(
        rendered.contains(
            "export type User = { id: number, posts_exists: boolean, posts?: Array<Post>, } & ({ posts_count?: number, posts_exists?: boolean, });"
        ),
        "{rendered}"
    );
}

mod renamed {
    pub mod models {
        use laravel::model::{HasMany, model};
        use laravel_typescript_transformer::typescript;

        #[typescript]
        #[model]
        pub struct Author {
            pub id: i64,
            #[serde(rename = "books_count")]
            pub total: i64,
            #[serde(rename = "has_books")]
            pub books_exists: bool,
            #[has_many]
            pub books: HasMany<Book>,
        }

        #[typescript]
        #[model]
        #[serde(rename_all = "camelCase")]
        pub struct Book {
            pub id: i64,
            pub author_id: i64,
            pub tags_count: i64,
            #[has_many]
            pub tags: HasMany<Tag>,
        }

        #[typescript]
        #[model]
        pub struct Tag {
            pub id: i64,
            pub book_id: i64,
        }
    }
}

#[test]
fn renamed_columns_and_aggregates_keep_their_keys() {
    let rendered = TypeScriptTransformer::new(
        TypeScriptConfig::default().auto_discover_types(["aggregate_columns::renamed::models"]),
    )
    .render()
    .unwrap();
    assert!(
        rendered.contains(
            "export type Author = { id: number, books_count: number, has_books: boolean, books?: Array<Book>, } & ({ books_count?: number, books_exists?: boolean, });"
        ),
        "{rendered}"
    );
    assert!(
        rendered.contains(
            "export type Book = { id: number, authorId: number, tagsCount: number, tags?: Array<Tag>, } & ({ tagsCount?: number, tagsExists?: boolean, });"
        ),
        "{rendered}"
    );
}
