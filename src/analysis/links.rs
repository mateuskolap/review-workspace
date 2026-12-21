//! Who calls each step's symbols and whom they call, among every symbol of the repository after the change, so
//! the reviewer can follow the code beyond what changed. For a removed symbol, its callers are the code that still
//! refers to it (spec, section 8.6).

use std::collections::{HashMap, HashSet};

use crate::analysis::generated::Generated;
use crate::analysis::language::for_path;
use crate::analysis::resolve::{Node, Resolver};
use crate::analysis::{ChangedSymbol, Link, Sources, StepDraft};
use crate::models::SymbolKind;

/// Files larger than this are left out of the index: they are data or bundles, not code anyone calls.
const LARGEST_FILE: usize = 512 * 1024;

/// Fills in the callers and callees of each step from the symbols it stands for.
pub fn attach(
    arranged: Vec<(StepDraft, Vec<ChangedSymbol>)>,
    sources: &dyn Sources,
    generated: &Generated,
) -> Vec<StepDraft> {
    let mut index = Index::of_head(sources, generated);
    let members: Vec<Vec<usize>> = arranged
        .iter()
        .enumerate()
        .map(|(position, (_, symbols))| symbols.iter().map(|symbol| index.place(symbol, position)).collect())
        .collect();

    let index = &index;
    let resolver = Resolver::new(&index.nodes);
    let names: HashSet<&str> = members
        .iter()
        .flatten()
        .filter_map(|&member| index.node(member).path.last().map(String::as_str))
        .collect();

    // Who uses a changed symbol, found in one pass over the repository...
    let mut callers: HashMap<usize, Vec<usize>> = HashMap::new();

    for caller in (0..index.nodes.len()).filter(|&entry| index.entries[entry].in_head) {
        for used in resolver.uses_named(caller, &names) {
            callers.entry(used).or_default().push(caller);
        }
    }

    arranged
        .into_iter()
        .zip(&members)
        .map(|((mut draft, _), members)| {
            let callees = members.iter().flat_map(|&member| {
                resolver
                    .uses(member)
                    .into_iter()
                    .filter(move |&callee| !index.is_framing(member, callee))
            });
            let callers = members.iter().flat_map(|&member| {
                callers
                    .get(&member)
                    .into_iter()
                    .flatten()
                    .copied()
                    .filter(move |&caller| index.node(caller).kind != SymbolKind::Impl)
                    .filter(move |&caller| !index.is_framing(caller, member))
            });

            draft.callees = index.links(callees, members);
            draft.callers = index.links(callers, members);

            draft
        })
        .collect()
}

/// Every symbol of the repository after the change, plus the removed symbols of the script.
struct Index {
    nodes: Vec<Option<Node>>,
    entries: Vec<Entry>,
}

/// Where an indexed symbol is, for the reviewer to find it.
struct Entry {
    name: String,
    kind: SymbolKind,
    line: u32,
    /// Whether the symbol is in the code after the change: the removed symbols of the script are not.
    in_head: bool,
    /// The step of the symbol, as a position in the script, when it changed.
    step: Option<usize>,
}

impl Index {
    fn of_head(sources: &dyn Sources, generated: &Generated) -> Self {
        let mut index = Self {
            nodes: Vec::new(),
            entries: Vec::new(),
        };

        for path in sources.head_files() {
            let Some(language) = for_path(&path) else {
                continue;
            };

            if generated.contains(&path) {
                continue;
            }

            let Some(source) = sources.after(&path).filter(|source| source.len() <= LARGEST_FILE) else {
                continue;
            };

            let parsed = language.parse(&path, &source);
            let module = parsed.namespace.clone().unwrap_or_else(|| language.module_path(&path));
            let is_test_file = language.is_test_file(&path);

            for symbol in parsed.symbols {
                index.entries.push(Entry {
                    name: symbol.name,
                    kind: symbol.kind,
                    line: *symbol.lines.start(),
                    in_head: true,
                    step: None,
                });
                index.nodes.push(Some(Node {
                    file: path.clone(),
                    family: language.family(),
                    module: module.clone(),
                    path: symbol.path,
                    kind: symbol.kind,
                    is_test: symbol.is_test || is_test_file,
                    references: symbol.references,
                    imports: parsed.imports.clone(),
                }));
            }
        }

        index
    }

    fn node(&self, index: usize) -> &Node {
        self.nodes[index].as_ref().expect("every indexed symbol has a node")
    }

    /// The entry of a step's symbol, marked with the step: the one read from the repository when the symbol is
    /// still there, or a new one for a symbol that was removed or that the repository's files do not hold.
    fn place(&mut self, symbol: &ChangedSymbol, position: usize) -> usize {
        let node = &symbol.node;
        let found = symbol.after.as_ref().and_then(|_| {
            self.nodes.iter().position(|candidate| {
                candidate.as_ref().is_some_and(|candidate| {
                    candidate.file == node.file && candidate.path == node.path && candidate.kind == node.kind
                })
            })
        });

        let entry = found.unwrap_or_else(|| {
            let code = symbol.after.as_ref().or(symbol.before.as_ref());

            self.entries.push(Entry {
                name: symbol.name.clone(),
                kind: node.kind,
                line: code.map_or(1, |code| code.first_line),
                in_head: symbol.after.is_some(),
                step: None,
            });
            self.nodes.push(Some(node.clone()));

            self.nodes.len() - 1
        });

        self.entries[entry].step = Some(position);

        entry
    }

    /// Whether a use only says that one symbol holds the other, as a type holds its methods: the methods of a
    /// class are not its callers, nor is the class something they call.
    fn is_framing(&self, user: usize, used: usize) -> bool {
        let (user, used) = (self.node(user), self.node(used));
        let holds = |outer: &Node, inner: &Node| {
            outer.file == inner.file && inner.path.len() > outer.path.len() && inner.path.starts_with(&outer.path)
        };

        holds(user, used) || holds(used, user)
    }

    /// The links to the entries, once each, leaving out the step's own symbols, in file and line order.
    fn links(&self, entries: impl Iterator<Item = usize>, members: &[usize]) -> Vec<Link> {
        let mut entries: Vec<usize> = entries.filter(|entry| !members.contains(entry)).collect();

        entries.sort_unstable();
        entries.dedup();

        let mut links: Vec<Link> = entries
            .into_iter()
            .map(|entry| {
                let found = &self.entries[entry];

                Link {
                    file_path: self.node(entry).file.clone(),
                    symbol_name: found.name.clone(),
                    symbol_kind: found.kind,
                    line: found.line,
                    step: found.step,
                }
            })
            .collect();

        links.sort_by(|a, b| (&a.file_path, a.line).cmp(&(&b.file_path, b.line)));

        links
    }
}
