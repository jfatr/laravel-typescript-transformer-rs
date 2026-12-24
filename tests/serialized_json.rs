//! The generated types against the JSON that laravel-rust really writes, not against the
//! TypeScript this crate expects of it: when an upgrade changes how a model serializes, these
//! tests fail.
//!
//! No database: a model that derives `Deserialize` reads its relations and aggregates back from
//! JSON, and serializes them through the code that a queried model uses. A key that laravel-rust
//! doesn't know is lost on the way, so a model that writes the JSON it read has every key of it.

use std::collections::BTreeMap;

use laravel_typescript_transformer::{TypeScriptConfig, TypeScriptTransformer};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

mod app {
    pub mod models {
        use laravel::db::Json;
        use laravel::model::{
            BelongsTo, BelongsToMany, HasMany, HasOne, MorphMany, MorphTo, MorphType, join_row,
            model, morph,
        };
        use laravel::numeric::Decimal;
        use laravel::str::{Ulid, Uuid};
        use laravel::time::Timestamp;
        use laravel_typescript_transformer::typescript;
        use serde::{Deserialize, Serialize};

        #[typescript]
        #[derive(Clone, Debug, Serialize, Deserialize, laravel::Enum)]
        #[serde(rename_all = "snake_case")]
        pub enum Status {
            Draft,
            InReview,
        }

        #[typescript]
        #[derive(Clone, Debug, Serialize, Deserialize)]
        pub struct Settings {
            pub theme: String,
        }

        #[typescript]
        #[model]
        #[derive(Deserialize)]
        pub struct User {
            pub id: Ulid,
            pub token: Uuid,
            #[serde(rename = "emailAddress")]
            pub email: String,
            pub settings: Json<Settings>,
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
        #[derive(Clone, Debug, Serialize, Deserialize, laravel::db::Embed)]
        pub struct Address {
            pub city: String,
        }

        #[typescript]
        #[model]
        #[derive(Deserialize)]
        pub struct Profile {
            pub id: i64,
            pub user_id: Ulid,
            #[embed]
            pub address: Address,
        }

        #[typescript]
        #[model]
        #[derive(Deserialize)]
        pub struct Role {
            pub id: i64,
            pub name: String,
        }

        #[typescript]
        #[join_row(table = "role_user")]
        #[derive(Deserialize)]
        pub struct Membership {
            pub expires_at: Option<Timestamp>,
        }

        #[typescript]
        #[model]
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        pub struct Post {
            pub id: i64,
            pub user_id: Ulid,
            pub status: Status,
            pub price: Decimal,
            #[belongs_to]
            pub user: BelongsTo<User>,
            #[morph_many(Comment::commentable)]
            pub reader_comments: MorphMany<Comment>,
        }

        #[typescript]
        #[morph]
        #[derive(Deserialize)]
        pub enum Commentable {
            Post(Post),
        }

        #[typescript]
        #[model]
        #[derive(Deserialize)]
        pub struct Comment {
            pub id: i64,
            pub commentable_type: MorphType<Commentable>,
            pub commentable_id: i64,
            #[morph_to]
            pub commentable: MorphTo<Commentable>,
        }
    }
}

use app::models::{Comment, Post, Profile, User};

const ULID: &str = "01arz3ndektsv4rrffq69g5fav";

/// The members of `name`'s declaration, and whether each is optional. A model's declaration is
/// one object, or two when it has aggregates: `{ .. } & ({ .. })`.
fn members(name: &str) -> BTreeMap<String, bool> {
    let types = TypeScriptTransformer::new(
        TypeScriptConfig::default().auto_discover_types(["serialized_json::app::models"]),
    )
    .transform()
    .unwrap();
    let declaration = &types.iter().find(|ty| ty.name == name).unwrap().declaration;

    let (mut members, mut depth, mut member) = (BTreeMap::new(), 0, String::new());
    for character in declaration.chars() {
        match character {
            '{' => depth += 1,
            '}' => depth -= 1,
            // Between the members of one of the objects, not of an object inside a member.
            ',' if depth == 1 => {
                let (key, _) = member.split_once(':').unwrap();
                let key = key.trim();
                members.insert(key.trim_end_matches('?').to_owned(), key.ends_with('?'));
                member.clear();
            }
            _ if depth == 1 => member.push(character),
            _ => {}
        }
        if depth == 0 {
            member.clear();
        }
    }
    members
}

/// The JSON that laravel-rust writes for the model that `json` describes.
fn serialized<M: DeserializeOwned + Serialize>(json: &Value) -> Value {
    serde_json::to_value(serde_json::from_value::<M>(json.clone()).unwrap()).unwrap()
}

/// Checks that `M` serializes as `bare` with nothing loaded and as `bare` and `loaded` with
/// everything, and that the TypeScript type has those keys: `bare`'s required, `loaded`'s optional.
fn assert_type_describes<M: DeserializeOwned + Serialize>(name: &str, bare: Value, loaded: Value) {
    assert_eq!(serialized::<M>(&bare), bare);

    let (Value::Object(bare), Value::Object(loaded)) = (bare, loaded) else {
        unreachable!("a model serializes as an object")
    };
    let expected: BTreeMap<String, bool> = bare
        .keys()
        .map(|key| (key.clone(), false))
        .chain(loaded.keys().map(|key| (key.clone(), true)))
        .collect();
    assert_eq!(members(name), expected);

    let everything = Value::Object(bare.into_iter().chain(loaded).collect());
    assert_eq!(serialized::<M>(&everything), everything);
}

fn user() -> Value {
    json!({
        "id": ULID,
        "token": "6ba7b810-9dad-11d1-80b4-00c04fd430c8",
        "emailAddress": "taylor@example.com",
        "settings": { "theme": "dark" },
        "created_at": "2026-12-24T10:00:00Z",
        "updated_at": null,
    })
}

fn profile() -> Value {
    json!({ "id": 1, "user_id": ULID, "address": { "city": "Little Rock" } })
}

fn post() -> Value {
    json!({ "id": 1, "userId": ULID, "status": "in_review", "price": "9.90" })
}

fn comment() -> Value {
    json!({ "id": 1, "commentable_type": "post", "commentable_id": 1 })
}

#[test]
fn relations_counts_and_existence_have_the_keys_of_the_json() {
    assert_type_describes::<User>(
        "User",
        user(),
        json!({
            "posts": [post()],
            "posts_count": 1,
            "posts_exists": true,
            "profile": profile(),
            "profile_count": 1,
            "profile_exists": true,
            "roles": [{ "id": 1, "name": "admin", "join": { "expires_at": null } }],
            "roles_count": 1,
            "roles_exists": true,
        }),
    );
}

#[test]
fn a_renamed_model_has_the_keys_of_the_json() {
    assert_type_describes::<Post>(
        "Post",
        post(),
        json!({
            "user": user(),
            "userCount": 1,
            "userExists": true,
            "readerComments": [comment()],
            "readerCommentsCount": 1,
            "readerCommentsExists": true,
        }),
    );
}

#[test]
fn a_morph_to_is_its_model_without_a_tag_or_aggregates() {
    assert_type_describes::<Comment>("Comment", comment(), json!({ "commentable": post() }));
}

#[test]
fn an_embed_is_an_object_under_its_field() {
    assert_type_describes::<Profile>("Profile", profile(), json!({}));
}

/// The README says that the other aggregates aren't typed: laravel-rust writes them, under keys
/// that depend on the query.
#[test]
fn other_aggregates_are_serialized_but_not_typed() {
    let mut json = user();
    json["posts_sum_price"] = json!("9.90");
    assert_eq!(serialized::<User>(&json), json);
    assert!(!members("User").contains_key("posts_sum_price"));
}

#[test]
fn values_have_the_types_of_the_json() {
    let types = TypeScriptTransformer::new(
        TypeScriptConfig::default().auto_discover_types(["serialized_json::app::models"]),
    )
    .render()
    .unwrap();
    insta::assert_snapshot!(types);
}
