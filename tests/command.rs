//! `typescript:transform` writes the configured file through laravel-rust's console.

use std::path::PathBuf;

use laravel::config::Env;
use laravel::testing::MakesConsoleRequests;
use laravel_typescript_transformer::{
    TypeScriptConfig, TypeScriptTransformerServiceProvider, typescript,
};

mod app {
    pub mod models {
        use laravel::model::{HasMany, model};
        use laravel_typescript_transformer::typescript;

        #[typescript]
        #[model]
        pub struct Author {
            pub id: i64,
            pub name: String,
            #[has_many]
            pub books: HasMany<Book>,
        }

        #[typescript]
        #[model]
        pub struct Book {
            pub id: i64,
            pub author_id: i64,
            pub title: String,
        }
    }
}

/// Outside `app::models`, for `--path`.
#[typescript]
#[derive(Debug, serde::Serialize)]
pub struct Elsewhere {
    /// A value.
    pub value: bool,
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "laravel-typescript-transformer-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn application(config: Option<TypeScriptConfig>, env: Env) -> laravel::Application {
    laravel::Application::configure()
        .replace_env(env)
        .with_providers(|providers| {
            providers.add(TypeScriptTransformerServiceProvider);
        })
        .with_config(move |sections, _| {
            if let Some(config) = config {
                sections.set(config);
            }
        })
        .create()
}

#[tokio::test]
async fn the_command_writes_the_configured_file() {
    let dir = temp_dir("configured");
    let output = dir.join("types/generated.d.ts");
    let app = application(
        Some(TypeScriptConfig::default().output_file(&output)),
        Env::default(),
    );

    app.command("typescript:transform")
        .await
        .assert_successful()
        .assert_output_contains("command::app::models::Author")
        .assert_error_output_contains("Transformed 3 Rust types to TypeScript");

    let written = std::fs::read_to_string(&output).unwrap();
    insta::assert_snapshot!(written);
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn the_output_file_comes_from_the_environment() {
    let dir = temp_dir("env");
    let output = dir.join("env.d.ts");
    let env = Env::from_iter([(
        "TYPESCRIPT_TRANSFORMER_OUTPUT_FILE",
        output.display().to_string(),
    )]);
    let app = application(None, env);

    app.command("typescript:transform")
        .await
        .assert_successful();

    assert!(
        std::fs::read_to_string(&output)
            .unwrap()
            .contains("export type Elsewhere")
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn options_override_the_path_and_the_output() {
    let dir = temp_dir("options");
    let configured = dir.join("configured.d.ts");
    let output = dir.join("models.d.ts");
    let app = application(
        Some(TypeScriptConfig::default().output_file(&configured)),
        Env::default(),
    );

    let command = format!(
        "typescript:transform --path command::app::models --output {}",
        output.display()
    );
    app.command(&command)
        .await
        .assert_successful()
        .assert_error_output_contains("Transformed 2 Rust types to TypeScript");

    let written = std::fs::read_to_string(&output).unwrap();
    assert!(written.contains("export type Book"), "{written}");
    assert!(!written.contains("Elsewhere"), "{written}");
    assert!(!configured.exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn the_configured_formatter_runs_by_default() {
    let dir = temp_dir("formatter");
    let output = dir.join("formatted.d.ts");
    // `sh -c` gets the file's path as `$0`.
    let app = application(
        Some(TypeScriptConfig::default().output_file(&output).formatter([
            "sh",
            "-c",
            "printf '// formatted\\n' >> \"$0\"",
        ])),
        Env::default(),
    );

    app.command("typescript:transform")
        .await
        .assert_successful();
    assert!(
        std::fs::read_to_string(&output)
            .unwrap()
            .ends_with("// formatted\n")
    );

    app.command("typescript:transform --no-format")
        .await
        .assert_successful();
    assert!(
        !std::fs::read_to_string(&output)
            .unwrap()
            .contains("// formatted")
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn a_failing_formatter_fails_the_command() {
    let dir = temp_dir("failing-formatter");
    let output = dir.join("formatted.d.ts");
    let app = application(
        Some(
            TypeScriptConfig::default()
                .output_file(&output)
                .formatter(["false"]),
        ),
        Env::default(),
    );

    app.command("typescript:transform")
        .await
        .assert_failed()
        .assert_error_output_contains("the formatter `false` failed");
    assert!(
        output.exists(),
        "the file is written before the formatter runs"
    );
    app.command("typescript:transform --no-format")
        .await
        .assert_successful();
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn format_without_a_formatter_warns() {
    let dir = temp_dir("no-formatter");
    let output = dir.join("plain.d.ts");
    let app = application(
        Some(TypeScriptConfig::default().output_file(&output)),
        Env::default(),
    );

    app.command("typescript:transform --format")
        .await
        .assert_successful()
        .assert_error_output_contains("No formatter is configured");
    std::fs::remove_dir_all(dir).unwrap();
}
