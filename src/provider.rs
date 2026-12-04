use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use crate::command::TransformCommand;
use crate::config::TypeScriptConfig;

/// Sets the [`TypeScriptConfig`] section from the environment and registers
/// `typescript:transform`.
///
/// ```
/// use laravel_typescript_transformer::{TypeScriptConfig, TypeScriptTransformerServiceProvider};
///
/// let app = laravel::Application::configure()
///     .replace_env(laravel::config::Env::default())
///     .with_providers(|providers| {
///         providers.add(TypeScriptTransformerServiceProvider);
///     })
///     .with_config(|config, _env| {
///         config.set(TypeScriptConfig::default().output_file("resources/js/types/generated.d.ts"));
///     })
///     .create();
/// # let _ = app;
/// ```
#[derive(Clone, Copy, Debug, Default)]
pub struct TypeScriptTransformerServiceProvider;

impl ServiceProvider for TypeScriptTransformerServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.set(TypeScriptConfig::from_env(env));
    }

    fn register(&self, app: &mut Registrar) {
        app.commands().add::<TransformCommand>();
    }
}
