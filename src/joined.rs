use std::fmt;
use std::marker::PhantomData;

use ts_rs::{Config, TS, TypeVisitor};

/// The TypeScript shape of a related model loaded through a many-to-many relation with a join
/// row, such as `BelongsToMany<Role, Membership>`: the model's fields and the join row under
/// `join`, as `laravel::model::Joined` serializes.
///
/// `#[typescript]` uses it for such relations; it's never constructed.
pub struct Joined<M: ?Sized, J: ?Sized>(PhantomData<fn() -> Box<M>>, PhantomData<fn() -> Box<J>>);

impl<M: ?Sized, J: ?Sized> fmt::Debug for Joined<M, J> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Joined")
    }
}

impl<M: TS + ?Sized + 'static, J: TS + ?Sized + 'static> TS for Joined<M, J> {
    type WithoutGenerics = Self;
    type OptionInnerType = Self;

    fn name(cfg: &Config) -> String {
        format!("{} & {{ join: {} }}", M::name(cfg), J::name(cfg))
    }

    fn inline(cfg: &Config) -> String {
        Self::name(cfg)
    }

    fn visit_dependencies(visitor: &mut impl TypeVisitor)
    where
        Self: 'static,
    {
        Self::visit_generics(visitor);
    }

    fn visit_generics(visitor: &mut impl TypeVisitor)
    where
        Self: 'static,
    {
        visitor.visit::<M>();
        M::visit_generics(visitor);
        visitor.visit::<J>();
        J::visit_generics(visitor);
    }
}
