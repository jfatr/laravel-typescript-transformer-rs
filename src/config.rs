use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use laravel::config::Env;
use ts_rs::TS;

use crate::registry::Collector;
use crate::replace;
use crate::transformer::{NativeEnumTransformer, Transformer};

/// The file that `typescript:transform` writes when the configuration names none, as the PHP
/// package's `resource_path('types/generated.d.ts')`.
pub const DEFAULT_OUTPUT_FILE: &str = "resources/types/generated.d.ts";

/// How the generated file declares its types.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Writer {
    /// `export type Post = { .. };` at the top level, so the file is a module to import from.
    Module,
    /// Every type inside `declare namespace <name> { .. }`, as the PHP package's
    /// `TypeDefinitionWriter` does, so the types are global, such as `App.Post`.
    Namespace(String),
}

/// The configuration of the transformer, the equivalent of the PHP package's
/// `config/typescript-transformer.php`.
///
/// [`TypeScriptTransformerServiceProvider`](crate::TypeScriptTransformerServiceProvider) sets
/// it from the environment as a config section. Replace it in the application's `with_config`
/// callback to change the rest:
///
/// ```
/// use laravel_typescript_transformer::{TypeScriptConfig, Writer};
///
/// let config = TypeScriptConfig::default()
///     .output_file("resources/js/types/generated.d.ts")
///     .auto_discover_types(["app::models", "app::http::data"])
///     .replace("Timestamp", "string")
///     .replace("Decimal", "number")
///     .native_enums(true)
///     .writer(Writer::Namespace("App".to_owned()));
/// # let _ = config;
/// ```
#[derive(Clone)]
pub struct TypeScriptConfig {
    pub(crate) output_file: PathBuf,
    pub(crate) auto_discover_types: Vec<String>,
    pub(crate) extra_types: Vec<fn(&mut Collector<'_>)>,
    pub(crate) transformers: Vec<Arc<dyn Transformer>>,
    pub(crate) replacements: BTreeMap<String, String>,
    pub(crate) writer: Writer,
    pub(crate) formatter: Option<Vec<String>>,
    pub(crate) native_enums: bool,
    pub(crate) large_int: String,
}

impl Default for TypeScriptConfig {
    fn default() -> Self {
        let replacements = replace::NAMES
            .iter()
            .map(|name| (replace::placeholder(name), "string".to_owned()))
            .collect();
        Self {
            output_file: PathBuf::from(DEFAULT_OUTPUT_FILE),
            auto_discover_types: Vec::new(),
            extra_types: Vec::new(),
            transformers: Vec::new(),
            replacements,
            writer: Writer::Module,
            formatter: None,
            native_enums: false,
            large_int: "number".to_owned(),
        }
    }
}

impl fmt::Debug for TypeScriptConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TypeScriptConfig")
            .field("output_file", &self.output_file)
            .field("auto_discover_types", &self.auto_discover_types)
            .field("extra_types", &self.extra_types.len())
            .field("transformers", &self.transformers)
            .field("replacements", &self.replacements)
            .field("writer", &self.writer)
            .field("formatter", &self.formatter)
            .field("native_enums", &self.native_enums)
            .field("large_int", &self.large_int)
            .finish()
    }
}

impl TypeScriptConfig {
    /// The default configuration with the values of the environment:
    /// `TYPESCRIPT_TRANSFORMER_OUTPUT_FILE` sets [`output_file`](Self::output_file).
    #[must_use]
    pub fn from_env(env: &Env) -> Self {
        let mut config = Self::default();
        if let Some(path) = env.get::<PathBuf>("TYPESCRIPT_TRANSFORMER_OUTPUT_FILE") {
            config.output_file = path;
        }
        config
    }

    /// The file to write, relative to the working directory unless absolute. Defaults to
    /// [`DEFAULT_OUTPUT_FILE`].
    #[must_use]
    pub fn output_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.output_file = path.into();
        self
    }

    /// Returns the file to write.
    #[must_use]
    pub fn output_path(&self) -> &Path {
        &self.output_file
    }

    /// Limits the `#[typescript]` types to those declared in the given modules or their
    /// submodules, such as `app::models`, as the PHP package's `auto_discover_types` limits
    /// discovery to directories. With no module, every `#[typescript]` type of the binary is
    /// collected. Types that a collected type uses are collected wherever they're declared.
    #[must_use]
    pub fn auto_discover_types<I, S>(mut self, modules: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.auto_discover_types = modules.into_iter().map(Into::into).collect();
        self
    }

    /// Collects `T` too, for a type that `#[typescript]` can't mark, such as one that derives
    /// `ts_rs::TS` in another crate.
    ///
    /// `T` needs a declaration of its own: adding a type such as `String` or `Vec<T>` makes
    /// [`TypeScriptTransformer::transform`](crate::TypeScriptTransformer::transform) fail.
    #[must_use]
    pub fn add<T: TS + 'static>(mut self) -> Self {
        self.extra_types.push(add_type::<T>);
        self
    }

    /// Adds a transformer, which runs before the ones added after it and before the built-in
    /// [`NativeEnumTransformer`].
    #[must_use]
    pub fn transformer(mut self, transformer: impl Transformer) -> Self {
        self.transformers.push(Arc::new(transformer));
        self
    }

    /// Writes `typescript` wherever the type `name` appears, as the PHP package's
    /// `default_type_replacements` does.
    ///
    /// `name` is either one of the Laravel types that serialize as strings, which are replaced
    /// by `string` by default — `Timestamp`, `Zoned`, `DateTime`, `Date`, `Time`, `Span`,
    /// `SignedDuration`, `Decimal`, `Uuid` and `Ulid` — or the TypeScript name of a collected
    /// type, which then isn't declared.
    #[must_use]
    pub fn replace(mut self, name: &str, typescript: impl Into<String>) -> Self {
        let key = if replace::NAMES.contains(&name) {
            replace::placeholder(name)
        } else {
            name.to_owned()
        };
        self.replacements.insert(key, typescript.into());
        self
    }

    /// How the file declares its types. Defaults to [`Writer::Module`].
    #[must_use]
    pub fn writer(mut self, writer: Writer) -> Self {
        self.writer = writer;
        self
    }

    /// A command that formats the written file, such as `["npx", "oxfmt"]` or
    /// `["npx", "prettier", "--write"]`. The file's path is its last argument.
    /// `typescript:transform` runs it after every write; `--no-format` skips it.
    #[must_use]
    pub fn formatter<I, S>(mut self, command: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.formatter = Some(command.into_iter().map(Into::into).collect());
        self
    }

    /// Declares the enums whose variants are all units as TypeScript `enum`s instead of unions
    /// of strings, as the PHP package's `transform_to_native_enums` does.
    #[must_use]
    pub fn native_enums(mut self, native: bool) -> Self {
        self.native_enums = native;
        self
    }

    /// The TypeScript type of `i64`, `u64`, `i128` and `u128`. Defaults to `number`, the type
    /// that `JSON.parse` gives them; ts-rs's own default is `bigint`.
    #[must_use]
    pub fn large_int(mut self, typescript: impl Into<String>) -> Self {
        self.large_int = typescript.into();
        self
    }

    pub(crate) fn transformers(&self) -> impl Iterator<Item = &dyn Transformer> {
        let native: Option<&dyn Transformer> = self.native_enums.then_some(&NativeEnumTransformer);
        self.transformers.iter().map(AsRef::as_ref).chain(native)
    }

    pub(crate) fn discovers(&self, module_path: &str) -> bool {
        self.auto_discover_types.is_empty()
            || self.auto_discover_types.iter().any(|module| {
                module_path == module
                    || module_path
                        .strip_prefix(module.as_str())
                        .is_some_and(|rest| rest.starts_with("::"))
            })
    }
}

fn add_type<T: TS + 'static>(collector: &mut Collector<'_>) {
    collector.__add::<T>();
}
