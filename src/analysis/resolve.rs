//! Finds which changed symbols each changed symbol uses. The syntax tree says what a piece of code mentions, not
//! what the mention means, so this is a heuristic by name, `use` and module path (spec, section 8.5).

use std::collections::{HashMap, HashSet};

use crate::analysis::language::{Import, Reference};
use crate::models::SymbolKind;

/// A changed symbol, as the dependency graph sees it.
#[derive(Clone, Debug)]
pub struct Node {
    pub file: String,
    /// The family of the language the symbol is written in: symbols only use symbols of their own family.
    pub family: &'static str,
    /// The module the file stands for (`cart` for `src/cart.rs`), or the namespace it declares.
    pub module: Vec<String>,
    /// The symbol's path inside the file, ending in its own name (`Cart::total`).
    pub path: Vec<String>,
    pub kind: SymbolKind,
    pub is_test: bool,
    pub references: Vec<Reference>,
    pub imports: Vec<Import>,
}

impl Node {
    /// Where the symbol lives in the whole crate: its module, then its path inside it.
    fn full_path(&self) -> Vec<String> {
        [self.module.clone(), self.path.clone()].concat()
    }
}

/// For each node, the nodes it uses, in ascending order. A symbol never uses itself, and only tests use tests.
pub fn resolve(nodes: &[Option<Node>]) -> Vec<Vec<usize>> {
    let resolver = Resolver::new(nodes);

    (0..nodes.len()).map(|index| resolver.uses(index)).collect()
}

pub struct Resolver<'a> {
    nodes: &'a [Option<Node>],
    /// The symbols that can be referred to, by the last segment of their path.
    by_name: HashMap<&'a str, Vec<usize>>,
}

impl<'a> Resolver<'a> {
    pub fn new(nodes: &'a [Option<Node>]) -> Self {
        let mut by_name: HashMap<&str, Vec<usize>> = HashMap::new();

        // An `impl` is not something code refers to: its type and its methods are...
        for (index, node) in nodes.iter().enumerate() {
            let Some(node) = node.as_ref().filter(|node| node.kind != SymbolKind::Impl) else {
                continue;
            };

            if let Some(name) = node.path.last() {
                by_name.entry(name).or_default().push(index);
            }
        }

        Self { nodes, by_name }
    }

    /// The nodes the node at `index` uses, in ascending order.
    pub fn uses(&self, index: usize) -> Vec<usize> {
        self.uses_where(index, |_| true)
    }

    /// The nodes among those named `names` (the last segment of their path) that the node at `index` uses. It
    /// skips the references that cannot lead to any of them, which makes reading a whole repository cheap.
    pub fn uses_named(&self, index: usize, names: &HashSet<&str>) -> Vec<usize> {
        let Some(node) = &self.nodes[index] else {
            return Vec::new();
        };

        self.uses_where(index, |reference| could_reach(node, reference, names))
    }

    fn uses_where(&self, index: usize, worth: impl Fn(&Reference) -> bool) -> Vec<usize> {
        let Some(node) = &self.nodes[index] else {
            return Vec::new();
        };

        let mut used: Vec<usize> = node
            .references
            .iter()
            .filter(|reference| worth(reference))
            .flat_map(|reference| self.resolve(index, node, reference))
            .filter(|&target| target != index)
            .collect();

        used.sort_unstable();
        used.dedup();

        used
    }
}

/// Whether a reference could reach a symbol named one of `names`: by one of its own segments, or by one of the
/// import it goes through.
fn could_reach(node: &Node, reference: &Reference, names: &HashSet<&str>) -> bool {
    let segments: &[String] = match reference {
        Reference::Name(name) | Reference::Method { name, .. } => std::slice::from_ref(name),
        Reference::Path(path) => path,
    };
    let named = |segments: &[String]| segments.iter().any(|segment| names.contains(segment.as_str()));

    named(segments)
        || node
            .imports
            .iter()
            .any(|import| segments.first() == Some(&import.name) && named(&import.path))
}

impl Resolver<'_> {
    fn node(&self, index: usize) -> &Node {
        self.nodes[index].as_ref().expect("an index taken from the symbols")
    }

    fn resolve(&self, from: usize, node: &Node, reference: &Reference) -> Vec<usize> {
        match reference {
            Reference::Name(name) => self.by_plain_name(from, node, name),
            Reference::Path(path) => self.by_path(from, node, path),
            Reference::Method { name, on_self } => self.by_method(from, node, name, *on_self),
        }
    }

    /// The symbols with this name that `node` is allowed to use: the ones of its language's family, and no tests,
    /// which are invisible to the code they test.
    fn named(&self, from: usize, node: &Node, name: &str) -> Vec<usize> {
        self.by_name
            .get(name)
            .into_iter()
            .flatten()
            .copied()
            .filter(|&candidate| {
                let other = self.node(candidate);

                candidate != from && other.family == node.family && (node.is_test || !other.is_test)
            })
            .collect()
    }

    /// `helper()` or `Cart`: free items, found through the file's imports, then its own symbols, then the ones of
    /// its module (a PHP namespace spans many files), then, if the name is unique among the changed symbols,
    /// anywhere (a glob import or a re-export brought it in).
    fn by_plain_name(&self, from: usize, node: &Node, name: &str) -> Vec<usize> {
        let free_items = |name: &str| -> Vec<usize> {
            self.named(from, node, name)
                .into_iter()
                .filter(|&candidate| self.node(candidate).kind != SymbolKind::Method)
                .collect()
        };
        let candidates = free_items(name);

        // An import may give the item another name (`use Cart as Basket`), so it is found by the one it has...
        let imported: Vec<usize> = node
            .imports
            .iter()
            .filter(|import| import.name == name || import.name == "*")
            .flat_map(|import| {
                let mut path = import.path.clone();

                if import.name == "*" {
                    path.push(name.to_owned());
                }

                let Some(real) = path.last() else {
                    return Vec::new();
                };

                self.matching(&free_items(real), &path, node.is_test)
            })
            .collect();

        if !imported.is_empty() {
            return imported;
        }

        // A name the file imports by name is that item, even when its path leads to no changed symbol: a module
        // may re-export it from one of its files (`@/components` for `components/pill.tsx`), and otherwise it is
        // not one of the changed symbols at all, as a package's `SegmentedControl` is not the app's...
        if let Some(import) = node.imports.iter().find(|import| import.name == name) {
            let Some((real, module)) = absolute(&import.path).split_last() else {
                return Vec::new();
            };

            let re_exported: Vec<usize> = free_items(real)
                .into_iter()
                .filter(|&candidate| {
                    let full = self.node(candidate).full_path();
                    let (_, home) = full.split_last().expect("a symbol has a name");

                    contains(home, module) || module.split_first().is_some_and(|(_, rest)| contains(home, rest))
                })
                .collect();

            return if re_exported.len() == 1 {
                re_exported
            } else {
                Vec::new()
            };
        }

        let in_file = self.in_same_file(&candidates, node);

        if !in_file.is_empty() {
            return in_file;
        }

        let in_module = self.in_same_module(&candidates, node);

        if in_module.len() == 1 {
            return in_module;
        }

        if candidates.len() == 1 { candidates } else { Vec::new() }
    }

    /// `Cart::new` or `shapes::area`. When the path leads nowhere among the changed symbols, the type it starts
    /// from still counts (`Shape::Circle` uses `Shape`).
    fn by_path(&self, from: usize, node: &Node, path: &[String]) -> Vec<usize> {
        let path = expand(node, path);

        let Some(name) = path.last() else {
            return Vec::new();
        };

        let candidates = self.named(from, node, name);
        let found = self.matching(&candidates, &path, node.is_test);

        if let Some(unique) = self.single(found, node) {
            return unique;
        }

        // A module re-exports what its files declare (`models::Cart` for `models::cart::Cart`), so the modules
        // in the path may not be the ones of the file. The type and the member still tell them apart...
        if let [.., owner, _] = path.as_slice()
            && owner.starts_with(char::is_uppercase)
        {
            let tail = &path[path.len() - 2..];
            let by_type: Vec<usize> = candidates
                .iter()
                .copied()
                .filter(|&candidate| self.node(candidate).full_path().ends_with(tail))
                .collect();

            if let Some(unique) = self.single(by_type, node) {
                return unique;
            }
        }

        let [owner @ .., _] = path.as_slice() else {
            return Vec::new();
        };

        let Some(owner_name) = owner.last() else {
            return Vec::new();
        };

        let types: Vec<usize> = self
            .named(from, node, owner_name)
            .into_iter()
            .filter(|&candidate| self.node(candidate).kind != SymbolKind::Method)
            .collect();
        let owners = self.matching(&types, owner, node.is_test);

        if owner.len() == 1 && owners.is_empty() {
            return self.by_plain_name(from, node, owner_name);
        }

        self.single(owners, node).unwrap_or_default()
    }

    /// `value.total()`: with `self` the methods of the same type win. Otherwise the type of `value` is not known,
    /// so the method counts only when its type is named elsewhere in the same code (`cart: &Cart`) and no other
    /// named type has a method called the same: `purchase.delete()` must not become a use of `Policy::delete`.
    fn by_method(&self, from: usize, node: &Node, name: &str, on_self: bool) -> Vec<usize> {
        let methods: Vec<usize> = self
            .named(from, node, name)
            .into_iter()
            .filter(|&candidate| self.node(candidate).kind == SymbolKind::Method)
            .collect();

        if on_self && let Some((_, owner)) = node.path.split_last() {
            let siblings: Vec<usize> = methods
                .iter()
                .copied()
                .filter(|&candidate| {
                    let other = self.node(candidate);

                    other.module == node.module && other.path.split_last().is_some_and(|(_, theirs)| theirs == owner)
                })
                .collect();

            if !siblings.is_empty() {
                return siblings;
            }
        }

        let mentioned: Vec<usize> = methods
            .into_iter()
            .filter(|&candidate| {
                let owner = self.node(candidate).path.iter().rev().nth(1);

                owner.is_some_and(|owner| node.references.iter().any(|reference| mentions(reference, owner)))
            })
            .collect();

        if mentioned.len() == 1 { mentioned } else { Vec::new() }
    }

    /// The candidates whose full path is what `path` spells out, taking the ends of both as the same path.
    fn matching(&self, candidates: &[usize], path: &[String], from_test: bool) -> Vec<usize> {
        let path = absolute(path);

        candidates
            .iter()
            .copied()
            .filter(|&candidate| {
                let full = self.node(candidate).full_path();

                !path.is_empty()
                    && (full.ends_with(path)
                        // A reference that starts with the crate's name, as tests outside the crate write them...
                        || (path.len() == full.len() + 1 && path.ends_with(&full) && (full.len() > 1 || from_test)))
            })
            .collect()
    }

    fn in_same_file(&self, candidates: &[usize], node: &Node) -> Vec<usize> {
        let in_file: Vec<usize> = candidates
            .iter()
            .copied()
            .filter(|&candidate| self.node(candidate).file == node.file)
            .collect();
        let scope = node.path.split_last().map(|(_, scope)| scope);

        // Inside a module, its own symbols come before the ones of the file's other modules...
        let in_scope: Vec<usize> = in_file
            .iter()
            .copied()
            .filter(|&candidate| self.node(candidate).path.split_last().map(|(_, scope)| scope) == scope)
            .collect();

        if in_scope.is_empty() { in_file } else { in_scope }
    }

    /// The only symbol among several that match: the one in the same file, then the one in the same module, or
    /// none if the match is ambiguous.
    fn single(&self, found: Vec<usize>, node: &Node) -> Option<Vec<usize>> {
        match found.len() {
            0 => None,
            1 => Some(found),
            _ => {
                let in_file = self.in_same_file(&found, node);

                if in_file.len() == 1 {
                    return Some(in_file);
                }

                let in_module = self.in_same_module(&found, node);

                Some(in_module).filter(|same| same.len() == 1)
            }
        }
    }

    /// The candidates of the node's own module, when it has one: a PHP namespace spans many files.
    fn in_same_module(&self, candidates: &[usize], node: &Node) -> Vec<usize> {
        candidates
            .iter()
            .copied()
            .filter(|&candidate| !node.module.is_empty() && self.node(candidate).module == node.module)
            .collect()
    }
}

/// Whether a reference names `name` anywhere, as a type on its own or as a segment of a path.
fn mentions(reference: &Reference, name: &str) -> bool {
    match reference {
        Reference::Name(other) => other == name,
        Reference::Path(segments) => segments.iter().any(|segment| segment == name),
        Reference::Method { .. } => false,
    }
}

/// Whether `inner` appears in `outer` as a run of consecutive segments.
fn contains(outer: &[String], inner: &[String]) -> bool {
    inner.is_empty() || outer.windows(inner.len()).any(|window| window == inner)
}

/// The path with its first segment replaced by what the file imports under that name.
fn expand(node: &Node, path: &[String]) -> Vec<String> {
    let Some((first, rest)) = path.split_first() else {
        return Vec::new();
    };

    match node.imports.iter().find(|import| &import.name == first) {
        Some(import) => [import.path.clone(), rest.to_vec()].concat(),
        None => path.to_vec(),
    }
}

/// The path without the `crate`, `self` and `super` it starts with, which only say where to begin.
fn absolute(path: &[String]) -> &[String] {
    let start = path
        .iter()
        .position(|segment| !matches!(segment.as_str(), "crate" | "self" | "super"))
        .unwrap_or(path.len());

    &path[start..]
}
