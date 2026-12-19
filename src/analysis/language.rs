use std::ops::RangeInclusive;

use crate::analysis::rust::Rust;
use crate::models::SymbolKind;

/// What the analysis needs from a programming language, so each one plugs in without touching the core.
pub trait Language: Sync {
    /// The name stored on steps (`rust`).
    fn name(&self) -> &'static str;

    fn handles(&self, path: &str) -> bool;

    /// The symbols declared in `source`, outer ones before the ones nested in them.
    fn symbols(&self, source: &str) -> Vec<Symbol>;
}

/// A named piece of code that gets its own step when it changes: a function, a type, an `impl`...
#[derive(Clone, Debug, PartialEq)]
pub struct Symbol {
    /// How the symbol is shown (`Greeter::greet`), with the modules and the `impl` it sits in.
    pub name: String,
    pub kind: SymbolKind,
    /// The 1-based lines the symbol spans, with the attributes and doc comments written above it.
    pub lines: RangeInclusive<u32>,
    /// The index of the symbol this one is nested in.
    pub parent: Option<usize>,
    /// Set for symbols that hold others (`impl`, `trait`, `mod`), the only ones with a header and a closing line.
    pub container: Option<Container>,
}

/// The lines of a container that only frame what is inside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Container {
    /// From the first line of the symbol up to the line that opens its body.
    pub header: RangeInclusive<u32>,
    /// The line that closes its body.
    pub closing: u32,
}

static LANGUAGES: [&dyn Language; 1] = [&Rust];

/// The language a file is analyzed as, when one is supported.
pub fn for_path(path: &str) -> Option<&'static dyn Language> {
    LANGUAGES.iter().copied().find(|language| language.handles(path))
}
