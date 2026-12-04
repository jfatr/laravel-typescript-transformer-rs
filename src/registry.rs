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

/// What the next root type is, set before a registration's `visit` runs.
#[derive(Clone, Copy)]
struct Root {
    kind: TypeKind,
    module_path: Option<&'static str>,
    variants: &'static [&'static str],
}

const OTHER: Root = Root {
    kind: TypeKind::Other,
    module_path: None,
    variants: &[],
};

/// Collects types and the types they use, through ts-rs.
#[doc(hidden)]
pub struct Collector<'a> {
    cfg: &'a Config,
    root: Root,
    pub(crate) types: BTreeMap<String, Collected>,
    pub(crate) conflicts: Vec<String>,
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
        Self {
            cfg,
            root: OTHER,
            types: BTreeMap::new(),
            conflicts: Vec::new(),
        }
    }

    pub(crate) fn register(&mut self, registration: &__Registration) {
        self.root = Root {
            kind: registration.kind,
            module_path: Some(registration.module_path),
            variants: registration.variants,
        };
        (registration.visit)(self);
        self.root = OTHER;
    }

    /// Collects the type that a registration names.
    #[doc(hidden)]
    pub fn __root<T: TS + 'static>(&mut self) {
        let root = self.root;
        self.collect::<T>(root);
    }

    /// Collects a type added by hand.
    #[doc(hidden)]
    pub fn __add<T: TS + 'static>(&mut self) {
        self.collect::<T>(OTHER);
    }

    fn collect<T: TS + 'static + ?Sized>(&mut self, root: Root) {
        let name = T::ident(self.cfg);
        let identity = type_name::<T::WithoutGenerics>();
        if let Some(existing) = self.types.get_mut(&name) {
            if existing.identity != identity {
                self.conflicts.push(format!(
                    "`{}` and `{}` are both named `{name}` in TypeScript",
                    existing.rust_name,
                    type_name::<T>()
                ));
            } else if existing.kind == TypeKind::Other && root.kind != TypeKind::Other {
                existing.kind = root.kind;
                existing.module_path = root.module_path;
                existing.variants = root.variants;
            }
            return;
        }
        self.types.insert(
            name.clone(),
            Collected {
                name,
                rust_name: type_name::<T>(),
                identity,
                kind: root.kind,
                module_path: root.module_path,
                variants: root.variants,
                declaration: T::decl(self.cfg),
                docs: T::docs(),
            },
        );
        T::visit_dependencies(self);
    }
}

impl TypeVisitor for Collector<'_> {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        // ts-rs gives a path only to the types it can declare: built-in types such as `String`
        // or `Vec<T>`, and the placeholders of `replace`, have none.
        if T::output_path().is_some() {
            self.collect::<T>(OTHER);
        }
    }
}
