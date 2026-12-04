# Conventions for laravel-typescript-transformer

This crate is a package for [laravel-rust](https://docs.rs/laravel-rust), a port of
[`spatie/laravel-typescript-transformer`](https://github.com/spatie/laravel-typescript-transformer). It
follows the conventions of Spatie's laravel-rust packages (`spatie-laravel-query-builder`,
`spatie-laravel-permission`) and of the framework itself. Review every change against these rules.

## Rust API

1. Follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/).
2. Every public type implements `Debug` (the `missing_debug_implementations` lint enforces it).
3. Every public item has documentation (`missing_docs`). A public function whose result fails documents
   its failures in an `# Errors` section (`clippy::missing_errors_doc`, part of `clippy::pedantic`).
4. Expected failures return `laravel::Error`, never panic. A panic is acceptable only for a broken
   invariant of this crate, with `unreachable!` and the reason.
5. No `unsafe` (`unsafe_code = "forbid"`).

## laravel-rust

6. Depend on `laravel-rust` with a caret requirement (`version = "0.2"`), never an exact pin (`=0.2.x`):
   an exact pin cannot be combined with applications on a newer patch.
7. Use the framework's public facade (`laravel::…`), never a `laravel-rust-*` crate directly and never a
   `#[doc(hidden)]` item (`__name`). Code that `#[typescript]` generates refers to this crate and ts-rs
   only, never to `laravel`.
8. Reuse what the framework owns: the command goes through `laravel::console` (`#[command]`,
   `Console::table`), the configuration is a section set by the service provider, and blocking work in a
   command runs through `laravel::task::spawn_blocking`.

## Behaviour

9. The generated TypeScript describes the JSON that the type serializes to, nothing else: a model's
   shape follows laravel-rust's `Serialize` (relations flatten as `<relation>` and `<relation>_count`,
   `#[serde(skip)]` columns disappear, `MorphType` is a string, a `#[morph]` enum is untagged). When
   laravel-rust changes how a model serializes, the shape changes with it.
10. ts-rs decides every type it can decide (serde attributes, generics, enums). This crate only adds what
    ts-rs can't see: laravel-rust's models and relations, the replaceable Laravel types, collection,
    configuration and the command. Never re-implement a ts-rs feature.
11. Behaviour follows the PHP package unless the README's comparison table says otherwise.

## Tests and docs

12. A bug fix comes with a regression test. Generated TypeScript is checked by `insta` snapshots in
    `tests/snapshots`; review every changed snapshot before accepting it. The command is tested through a
    real laravel-rust application (`MakesConsoleRequests`).
13. A change to the public API, to the generated shape or to the configuration updates the README example
    and the comparison table with the PHP package.
14. `Cargo.lock` stays committed, including for this library, so CI and advisory checks are reproducible.
15. Nothing is pushed or published without the maintainer's say-so.
16. `scripts/check` must pass: formatting, clippy with `-D warnings`, tests, doctests and docs with
    `-D warnings`.
