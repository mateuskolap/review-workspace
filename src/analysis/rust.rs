use tree_sitter::{Node, Parser};

use crate::analysis::language::{Container, Language, Symbol};
use crate::models::SymbolKind;

pub struct Rust;

impl Language for Rust {
    fn name(&self) -> &'static str {
        "rust"
    }

    fn handles(&self, path: &str) -> bool {
        path.ends_with(".rs")
    }

    fn symbols(&self, source: &str) -> Vec<Symbol> {
        let mut parser = Parser::new();

        if parser.set_language(&tree_sitter_rust::LANGUAGE.into()).is_err() {
            return Vec::new();
        }

        let Some(tree) = parser.parse(source, None) else {
            return Vec::new();
        };

        let mut symbols = Vec::new();
        collect(tree.root_node(), source, &Scope::default(), None, &mut symbols);

        symbols
    }
}

/// Where the symbols of a body live, which decides their names and whether a `fn` is a method.
#[derive(Default)]
struct Scope {
    /// What goes before a member's name: the modules and the type it belongs to (`shapes::Circle::`).
    prefix: String,
    /// Set inside an `impl` or a `trait`.
    in_type: bool,
}

struct Declared {
    name: String,
    kind: SymbolKind,
    /// The scope of the symbol's body, for the ones that have one.
    members: Scope,
}

/// Adds the symbols declared directly in `parent` (a file or a body), then the ones nested in the containers found.
fn collect(parent: Node, source: &str, scope: &Scope, parent_symbol: Option<usize>, symbols: &mut Vec<Symbol>) {
    let mut cursor = parent.walk();

    for node in parent.children(&mut cursor) {
        let Some(declared) = declare(node, source, scope) else {
            continue;
        };

        let body = node
            .child_by_field_name("body")
            .filter(|_| declared.kind.holds_symbols());
        let first = first_line(node);
        let index = symbols.len();

        symbols.push(Symbol {
            name: declared.name,
            kind: declared.kind,
            lines: first..=last_line(node),
            parent: parent_symbol,
            container: body.map(|body| Container {
                header: first..=(body.start_position().row as u32 + 1),
                closing: last_line(node),
            }),
        });

        if let Some(body) = body {
            collect(body, source, &declared.members, Some(index), symbols);
        }
    }
}

/// The symbol a node declares, if it is one. Items inside function bodies are not symbols of their own.
fn declare(node: Node, source: &str, scope: &Scope) -> Option<Declared> {
    let text = |field: &str| {
        node.child_by_field_name(field)
            .map(|child| collapse_whitespace(&source[child.byte_range()]))
    };
    let named = |kind, members: Scope| {
        let name = format!("{}{}", scope.prefix, text("name")?);

        Some(Declared { name, kind, members })
    };

    match node.kind() {
        "function_item" => {
            let kind = if scope.in_type {
                SymbolKind::Method
            } else {
                SymbolKind::Function
            };

            named(kind, Scope::default())
        }
        "struct_item" => named(SymbolKind::Struct, Scope::default()),
        "enum_item" => named(SymbolKind::Enum, Scope::default()),
        "trait_item" => {
            let name = format!("{}{}", scope.prefix, text("name")?);
            let members = Scope {
                prefix: format!("{name}::"),
                in_type: true,
            };

            Some(Declared {
                name,
                kind: SymbolKind::Trait,
                members,
            })
        }
        "impl_item" => {
            let target = text("type")?;
            let owner = target.split('<').next().unwrap_or(&target);

            let (name, prefix) = match text("trait") {
                Some(contract) => (
                    format!("impl {contract} for {target}"),
                    format!("{}<{owner} as {contract}>::", scope.prefix),
                ),
                None => (format!("impl {target}"), format!("{}{owner}::", scope.prefix)),
            };

            Some(Declared {
                name,
                kind: SymbolKind::Impl,
                members: Scope { prefix, in_type: true },
            })
        }
        // A `mod name;` declaration has no body, so it is not a symbol with code to review...
        "mod_item" if node.child_by_field_name("body").is_some() => {
            let name = format!("{}{}", scope.prefix, text("name")?);
            let members = Scope {
                prefix: format!("{name}::"),
                in_type: false,
            };

            Some(Declared {
                name,
                kind: SymbolKind::Module,
                members,
            })
        }
        _ => None,
    }
}

/// The first line of a node, taking in the attributes and comments written right above it.
fn first_line(node: Node) -> u32 {
    let mut first = node.start_position().row;
    let mut current = node;

    while let Some(previous) = current.prev_sibling() {
        let attached = match previous.kind() {
            "attribute_item" => true,
            "line_comment" | "block_comment" => on_own_line(previous),
            _ => false,
        };

        if !attached || last_row(previous) + 1 < first {
            break;
        }

        first = previous.start_position().row;
        current = previous;
    }

    first as u32 + 1
}

/// A comment that starts its own line, as opposed to one trailing code, and that isn't an inner `//!` doc comment.
fn on_own_line(comment: Node) -> bool {
    let alone = comment
        .prev_sibling()
        .is_none_or(|previous| last_row(previous) < comment.start_position().row);

    alone && !is_inner_doc(comment)
}

fn is_inner_doc(comment: Node) -> bool {
    let mut cursor = comment.walk();

    comment
        .children(&mut cursor)
        .any(|child| child.kind() == "inner_doc_comment_marker")
}

fn last_line(node: Node) -> u32 {
    last_row(node) as u32 + 1
}

/// The 0-based row of a node's last character, ignoring a trailing newline some tokens swallow.
fn last_row(node: Node) -> usize {
    let end = node.end_position();

    if end.column == 0 && end.row > node.start_position().row {
        end.row - 1
    } else {
        end.row
    }
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
