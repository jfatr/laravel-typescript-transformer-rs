//! Snapshots of the TypeScript of laravel-rust models: columns, casts, relations and serde.
// A `#[morph]` enum holds its models by value, as laravel-rust's own examples do.
#![allow(clippy::large_enum_variant)]

use laravel_typescript_transformer::{TypeScriptConfig, TypeScriptTransformer};

mod app {
    pub mod models {
        use laravel::hash::PasswordHash;
        use laravel::model::{
            BelongsTo, BelongsToMany, HasMany, HasOne, MorphMany, MorphTo, MorphType, join_row,
            model, morph,
        };
        use laravel::numeric::Decimal;
        use laravel::str::Uuid;
        use laravel::time::Timestamp;
        use laravel_typescript_transformer::typescript;

        /// The state of a post.
        #[typescript]
        #[derive(Clone, Debug, serde::Serialize, serde::Deserialize, laravel::Enum)]
        #[serde(rename_all = "snake_case")]
        pub enum Status {
            Draft,
            InReview,
            Published,
        }

        /// A JSON column.
        #[typescript]
        #[derive(Clone, Debug, serde::Serialize, serde::Deserialize, laravel::db::Json)]
        pub struct Settings {
            pub theme: String,
            pub notifications: bool,
        }

        /// A user of the blog.
        #[typescript]
        #[model]
        pub struct User {
            pub id: i64,
            pub uuid: Uuid,
            pub name: String,
            #[serde(skip)]
            pub password: PasswordHash,
            #[serde(rename = "emailAddress")]
            pub email: String,
            pub settings: Settings,
            pub created_at: Timestamp,
            pub updated_at: Option<Timestamp>,
            #[has_many]
            pub posts: HasMany<Post>,
            #[has_one]
            pub profile: HasOne<Profile>,
            #[belongs_to_many]
            pub roles: BelongsToMany<Role, Membership>,
        }

        #[typescript]
        #[model]
        pub struct Profile {
            pub id: i64,
            pub user_id: i64,
            #[typescript(type = "`https://${string}`")]
            pub website: String,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub bio: Option<String>,
            #[serde(skip_serializing_if = "String::is_empty")]
            pub nickname: String,
        }

        #[typescript]
        #[model]
        pub struct Role {
            pub id: i64,
            pub name: String,
        }

        #[typescript]
        #[join_row(table = "role_user")]
        pub struct Membership {
            pub expires_at: Option<Timestamp>,
        }

        #[typescript]
        #[model]
        pub struct Post {
            pub id: i64,
            pub user_id: Option<i64>,
            pub title: String,
            pub status: Status,
            pub price: Decimal,
            #[typescript(skip)]
            pub internal_notes: String,
            #[belongs_to]
            pub user: BelongsTo<Option<User>>,
            #[morph_many(Comment::commentable)]
            pub comments: MorphMany<Comment>,
        }

        #[typescript]
        #[morph]
        pub enum Commentable {
            Post(Post),
            Video(Video),
        }

        #[typescript]
        #[model]
        pub struct Video {
            pub id: i64,
            pub tag_model_id: i64,
            pub url: String,
        }

        #[typescript]
        #[model]
        pub struct Comment {
            pub id: i64,
            pub body: String,
            pub commentable_type: MorphType<Commentable>,
            pub commentable_id: i64,
            #[morph_to]
            pub commentable: MorphTo<Commentable>,
        }

        /// A model whose keys are camelCase.
        #[typescript(rename = "Tag")]
        #[model]
        #[serde(rename_all = "camelCase")]
        pub struct TagModel {
            pub id: i64,
            pub display_name: String,
            #[has_many]
            pub tagged_videos: HasMany<Video>,
        }
    }
}

fn render(module: &str) -> String {
    TypeScriptTransformer::new(TypeScriptConfig::default().auto_discover_types([module]))
        .render()
        .unwrap()
}

#[test]
fn models() {
    insta::assert_snapshot!(render("models::app::models"));
}

#[test]
fn replacements_apply_to_model_columns() {
    let rendered = TypeScriptTransformer::new(
        TypeScriptConfig::default()
            .auto_discover_types(["models::app::models"])
            .replace("Timestamp", "Date")
            .replace("Decimal", "number")
            .replace("Settings", "Record<string, unknown>"),
    )
    .render()
    .unwrap();
    insta::assert_snapshot!(rendered);
}

#[test]
fn large_integers_can_be_bigint() {
    let rendered = TypeScriptTransformer::new(
        TypeScriptConfig::default()
            .auto_discover_types(["models::app::models"])
            .large_int("bigint"),
    )
    .render()
    .unwrap();
    assert!(
        rendered.contains("export type Role = { id: bigint, name: string, };"),
        "{rendered}"
    );
}
