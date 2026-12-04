use std::path::PathBuf;

use laravel::console::{Console, clap};

use crate::config::TypeScriptConfig;
use crate::transform::TypeScriptTransformer;

/// `typescript:transform`: writes the TypeScript file, as the PHP package's
/// `php artisan typescript:transform` does.
///
/// It reads the [`TypeScriptConfig`] section, or the default configuration when the
/// application set none.
#[derive(Debug, clap::Parser)]
#[command(
    name = "typescript:transform",
    about = "Map Rust structures to TypeScript"
)]
pub struct TransformCommand {
    /// Only collect the `#[typescript]` types of this module and its submodules, such as
    /// `app::models`.
    #[arg(long)]
    pub path: Option<String>,
    /// Write to this file instead of the configured one.
    #[arg(long)]
    pub output: Option<PathBuf>,
    /// Run the configured formatter on the written file. It runs by default whenever one is
    /// configured; the flag only warns when none is.
    #[arg(long, overrides_with = "no_format")]
    pub format: bool,
    /// Leave the written file as ts-rs wrote it, without running the formatter.
    #[arg(long, overrides_with = "format")]
    pub no_format: bool,
}

#[laravel::console::command]
impl TransformCommand {
    async fn handle(self, console: &mut Console) -> laravel::Result<()> {
        let mut config = laravel::config::config()
            .get::<TypeScriptConfig>()
            .cloned()
            .unwrap_or_default();
        if let Some(path) = self.path {
            config = config.auto_discover_types([path]);
        }
        if let Some(output) = self.output {
            config = config.output_file(output);
        }

        if self.format && config.formatter.is_none() {
            console.warn("No formatter is configured: set one with `TypeScriptConfig::formatter`.");
        }
        let format = !self.no_format;
        // Writing the file and running the formatter block, so they run off the async runtime.
        let written = laravel::task::spawn_blocking(move || -> laravel::Result<_> {
            let transformer = TypeScriptTransformer::new(config);
            let written = transformer.write()?;
            if format {
                transformer.format(&written.path)?;
            }
            Ok(written)
        })
        .await??;

        console.table(
            ["Rust type", "TypeScript type"],
            written
                .types
                .iter()
                .map(|ty| [ty.rust_name, ty.name.as_str()]),
        );
        console.info(format!(
            "Transformed {} Rust types to TypeScript in {}",
            written.types.len(),
            written.path.display()
        ));
        Ok(())
    }
}
