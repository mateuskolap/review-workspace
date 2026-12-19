use std::ops::RangeInclusive;

use crate::analysis::rust::Rust;
use crate::models::SymbolKind;

/// What the analysis needs from a programming language, so each one plugs in without touching the core.
pub trait Language: Sync {
    /// The name stored on steps (`rust`).
    fn name(&self) -> &'static str;

    fn handles(&self, path: &str) -> bool;

    /// What `source` declares and what it imports, with the symbols' outer ones before the ones nested in them.
    fn parse(&self, source: &str) -> Parsed;

    /// Where a file sits in the language's module tree (`src/cart/mod.rs` is `cart`), to tell apart symbols that
    /// share a name.
    fn module_path(&self, path: &str) -> Vec<String>;

    /// Whether the whole file is test code, as the files under `tests/` are.
    fn is_test_file(&self, path: &str) -> bool;
}

/// The result of reading one version of a file.
#[derive(Clone, Debug, Default)]
pub struct Parsed {
    pub symbols: Vec<Symbol>,
    pub imports: Vec<Import>,
}

/// A name brought into a file from another module: `use crate::cart::total;`.
#[derive(Clone, Debug, PartialEq)]
pub struct Import {
    /// How the file refers to it, or `*` when the import brings in everything a module declares.
    pub name: String,
    /// The module path it comes from, ending in the imported name unless it is a `*` import.
    pub path: Vec<String>,
}

/// Something a symbol's code uses, as far as reading the syntax tells: the building block of the dependency graph.
#[derive(Clone, Debug, PartialEq)]
pub enum Reference {
    /// A name used on its own: a function call (`helper()`) or a type (`Cart`).
    Name(String),
    /// A path (`Cart::new`, `shapes::area`), already with `Self` replaced by the type it stands for.
    Path(Vec<String>),
    /// A method called on a value (`cart.total()`), where only the method's name is known.
    Method { name: String, on_self: bool },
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
    /// The modules and the type the symbol sits in, then its own name: what other code writes to reach it.
    pub path: Vec<String>,
    /// What the symbol's own code uses, leaving out the code of the symbols nested in it.
    pub references: Vec<Reference>,
    /// Whether the symbol is test code: a test, or something inside a test module.
    pub is_test: bool,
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
