use std::any::type_name;
use std::collections::BTreeMap;
use std::fmt;

use ts_rs::{Config, TS, TypeVisitor};

use crate::transformer::TypeKind;

/// A type that `#[typescript]` registered.
#[doc(hidden)]
#[derive(Debug)]
pub struct __Registration {
    pub module_path: &'static str,
    pub kind: TypeKind,
    pub variants: &'static [&'static str],
    /// The type's [`type_name`] without generics, as the collector identifies types.
    pub identity: fn() -> &'static str,
    pub visit: fn(&mut Collector<'_>),
}

inventory::collect!(__Registration);

pub(crate) fn registrations() -> impl Iterator<Item = &'static __Registration> {
    inventory::iter::<__Registration>.into_iter()
}

/// A type found while collecting, before transformers run.
#[derive(Debug)]
pub(crate) struct Collected {
    pub(crate) name: String,
    pub(crate) rust_name: &'static str,
    pub(crate) identity: &'static str,
    pub(crate) kind: TypeKind,
    pub(crate) module_path: Option<&'static str>,
    pub(crate) variants: &'static [&'static str],
    pub(crate) declaration: String,
    pub(crate) docs: Option<String>,
}

/// What `#[typescript]` marked a type as, wherever the collector reaches it.
#[derive(Clone, Copy)]
struct Marked {
    kind: TypeKind,
    module_path: Option<&'static str>,
    variants: &'static [&'static str],
}

const OTHER: Marked = Marked {
    kind: TypeKind::Other,
    module_path: None,
    variants: &[],
};

/// Collects types and the types they use, through ts-rs.
#[doc(hidden)]
pub struct Collector<'a> {
    cfg: &'a Config,
    /// Every `#[typescript]` type, discovered or not, by identity: a marked type keeps its kind
    /// when it's only reached as another type's dependency.
    marked: BTreeMap<&'static str, Marked>,
    pub(crate) types: BTreeMap<String, Collected>,
    pub(crate) conflicts: Vec<String>,
    pub(crate) errors: Vec<String>,
}

impl fmt::Debug for Collector<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Collector")
            .field("types", &self.types.keys())
            .finish()
    }
}

impl<'a> Collector<'a> {
    pub(crate) fn new(cfg: &'a Config) -> Self {
        let marked = registrations()
            .map(|registration| {
                (
                    (registration.identity)(),
                    Marked {
                        kind: registration.kind,
                        module_path: Some(registration.module_path),
                        variants: registration.variants,
                    },
                )
            })
            .collect();
        Self {
            cfg,
            marked,
            types: BTreeMap::new(),
            conflicts: Vec::new(),
            errors: Vec::new(),
        }
    }

    pub(crate) fn register(&mut self, registration: &__Registration) {
        (registration.visit)(self);
    }

    /// Collects the type that a registration names.
    #[doc(hidden)]
    pub fn __root<T: TS + 'static>(&mut self) {
        self.collect::<T>();
    }

    /// Collects a type added by hand. A type that ts-rs can't declare, such as `String`, is an
    /// error.
    #[doc(hidden)]
    pub fn __add<T: TS + 'static>(&mut self) {
        if declarable::<T>() {
            self.collect::<T>();
        } else {
            self.errors.push(format!(
                "`{}` has no TypeScript declaration of its own: add a struct or an enum that derives `TS`",
                type_name::<T>()
            ));
        }
    }

    fn collect<T: TS + 'static + ?Sized>(&mut self) {
        let name = T::ident(self.cfg);
        let identity = type_name::<T::WithoutGenerics>();
        if let Some(existing) = self.types.get(&name) {
            if existing.identity != identity {
                let path =
                    |rust_name: &str| rust_name.split('<').next().unwrap_or(rust_name).to_owned();
                self.conflicts
                    .push(if path(existing.rust_name) == path(type_name::<T>()) {
                        // ts-rs names a const generic type without its const arguments, and declares
                        // each of them with its own shape.
                        format!(
                            "`{}` and `{}` are one TypeScript type `{name}` with different const \
                         arguments: use one, or write `#[ts(inline)]` on the field so it's \
                         declared in place",
                            existing.rust_name,
                            type_name::<T>()
                        )
                    } else {
                        format!(
                            "`{}` and `{}` are both named `{name}` in TypeScript: rename one with \
                         `#[typescript(rename = \"..\")]`",
                            existing.rust_name,
                            type_name::<T>()
                        )
                    });
            }
            return;
        }
        let marked = self.marked.get(identity).copied().unwrap_or(OTHER);
        self.types.insert(
            name.clone(),
            Collected {
                name,
                rust_name: type_name::<T>(),
                identity,
                kind: marked.kind,
                module_path: marked.module_path,
                variants: marked.variants,
                declaration: T::decl(self.cfg),
                docs: T::docs(),
            },
        );
        T::visit_dependencies(self);
    }
}

/// Whether ts-rs can declare `T`. Built-in types such as `String` or `Vec<T>`, and the
/// placeholders of `replace`, have no output path: their `decl` panics.
fn declarable<T: TS + ?Sized>() -> bool {
    T::output_path().is_some()
}

impl TypeVisitor for Collector<'_> {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        if declarable::<T>() {
            self.collect::<T>();
        }
    }
}
