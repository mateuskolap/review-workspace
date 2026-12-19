use tree_sitter::{Node, Parser};

use crate::analysis::language::{Container, Import, Language, Parsed, Reference, Symbol};
use crate::models::SymbolKind;

pub struct Rust;

impl Language for Rust {
    fn name(&self) -> &'static str {
        "rust"
    }

    fn handles(&self, path: &str) -> bool {
        path.ends_with(".rs")
    }

    fn parse(&self, source: &str) -> Parsed {
        let mut parser = Parser::new();

        if parser.set_language(&tree_sitter_rust::LANGUAGE.into()).is_err() {
            return Parsed::default();
        }

        let Some(tree) = parser.parse(source, None) else {
            return Parsed::default();
        };

        let mut symbols = Vec::new();
        let mut imports = Vec::new();
        collect(tree.root_node(), source, &Scope::default(), None, &mut symbols);
        collect_imports(tree.root_node(), source, &mut imports);

        Parsed { symbols, imports }
    }

    fn module_path(&self, path: &str) -> Vec<String> {
        let parts: Vec<&str> = path.trim_end_matches(".rs").split('/').collect();
        let inside_src = parts
            .iter()
            .rposition(|part| *part == "src")
            .map_or(&parts[..], |at| &parts[at + 1..]);
        let mut module: Vec<String> = inside_src.iter().map(|part| (*part).to_owned()).collect();

        // `lib.rs` and `main.rs` are the crate's root, and `mod.rs` stands for the folder it is in...
        if matches!(module.last().map(String::as_str), Some("lib" | "main" | "mod")) {
            module.pop();
        }

        module
    }

    fn is_test_file(&self, path: &str) -> bool {
        path.starts_with("tests/") || path.contains("/tests/")
    }
}

/// Where the symbols of a body live, which decides their names, their paths and what they inherit.
#[derive(Clone, Default)]
struct Scope {
    /// What goes before a member's name: the modules and the type it belongs to (`shapes::Circle::`).
    prefix: String,
    /// The modules and the type a member's path starts with.
    path: Vec<String>,
    /// Set inside an `impl` or a `trait`.
    in_type: bool,
    /// The type `Self` stands for inside an `impl` or a `trait`.
    self_type: Option<String>,
    /// Set inside a test module, where everything is test code.
    in_test: bool,
    /// What the header of the `impl` or `trait` uses, which every member of it uses too.
    inherited: Vec<Reference>,
}

struct Declared {
    name: String,
    kind: SymbolKind,
    path: Vec<String>,
    is_test: bool,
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

        let mut references = scope.inherited.clone();
        references.extend(own_references(node, body, source, scope, &declared.members));

        symbols.push(Symbol {
            name: declared.name,
            kind: declared.kind,
            lines: first..=last_line(node),
            parent: parent_symbol,
            container: body.map(|body| Container {
                header: first..=(body.start_position().row as u32 + 1),
                closing: last_line(node),
            }),
            path: declared.path,
            references,
            is_test: declared.is_test,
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
    let attributes = attributes(node, source);
    let is_test = scope.in_test || attributes.iter().any(|attribute| is_test_attribute(attribute));
    let path_of = |leaf: &str| {
        let mut path = scope.path.clone();
        path.push(leaf.to_owned());

        path
    };
    let named = |kind, members: Scope| {
        let leaf = text("name")?;

        Some(Declared {
            name: format!("{}{leaf}", scope.prefix),
            kind,
            path: path_of(&leaf),
            is_test,
            members,
        })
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
            let leaf = text("name")?;
            let members = Scope {
                prefix: format!("{}{leaf}::", scope.prefix),
                path: path_of(&leaf),
                in_type: true,
                self_type: Some(leaf.clone()),
                in_test: is_test,
                inherited: vec![Reference::Name(leaf.clone())],
            };

            Some(Declared {
                name: format!("{}{leaf}", scope.prefix),
                kind: SymbolKind::Trait,
                path: path_of(&leaf),
                is_test,
                members,
            })
        }
        "impl_item" => {
            let target = text("type")?;
            let owner = target.split('<').next().unwrap_or(&target).to_owned();
            let contract = text("trait");

            let (name, prefix) = match &contract {
                Some(contract) => (
                    format!("impl {contract} for {target}"),
                    format!("{}<{owner} as {contract}>::", scope.prefix),
                ),
                None => (format!("impl {target}"), format!("{}{owner}::", scope.prefix)),
            };

            // The members of an `impl` use the type and the trait it names, as they have no mention of them...
            let mut header = Vec::new();

            for field in ["type", "trait"] {
                if let Some(child) = node.child_by_field_name(field) {
                    visit(child, source, Some(&owner), &mut header);
                }
            }

            let members = Scope {
                prefix,
                path: path_of(&owner),
                in_type: true,
                self_type: Some(owner),
                in_test: is_test,
                inherited: header,
            };

            Some(Declared {
                name,
                kind: SymbolKind::Impl,
                path: members.path.clone(),
                is_test,
                members,
            })
        }
        // A `mod name;` declaration has no body, so it is not a symbol with code to review...
        "mod_item" if node.child_by_field_name("body").is_some() => {
            let leaf = text("name")?;
            let is_test_module =
                is_test || attributes.iter().any(|attribute| attribute == "cfg(test)") || leaf == "tests";
            let members = Scope {
                prefix: format!("{}{leaf}::", scope.prefix),
                path: path_of(&leaf),
                in_type: false,
                self_type: None,
                in_test: is_test_module,
                inherited: Vec::new(),
            };

            Some(Declared {
                name: format!("{}{leaf}", scope.prefix),
                kind: SymbolKind::Module,
                path: path_of(&leaf),
                is_test: is_test_module,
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

/// The attributes written right above a node, without their `#[` and `]` and with the spaces squeezed out.
fn attributes(node: Node, source: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut current = node;

    while let Some(previous) = current.prev_sibling() {
        match previous.kind() {
            "attribute_item" => {
                let text: String = source[previous.byte_range()].split_whitespace().collect();

                found.push(text.trim_start_matches("#[").trim_end_matches(']').to_owned());
            }
            "line_comment" | "block_comment" => {}
            _ => break,
        }

        current = previous;
    }

    found
}

/// `#[test]`, `#[tokio::test]`, `#[laravel::test]`, `#[test_case(..)]`... anything whose path ends in `test`.
fn is_test_attribute(attribute: &str) -> bool {
    let path = attribute.split(['(', '=']).next().unwrap_or(attribute);

    path.rsplit("::").next() == Some("test")
}

/// What a symbol's own code uses. Symbols nested in a container are left to their own references, since each
/// one is a step of its own.
fn own_references(node: Node, body: Option<Node>, source: &str, scope: &Scope, members: &Scope) -> Vec<Reference> {
    let self_type = scope.self_type.as_deref();
    let mut found = Vec::new();

    let Some(body) = body else {
        visit(node, source, self_type, &mut found);

        return found;
    };

    let mut cursor = node.walk();

    for child in node.children(&mut cursor) {
        if child.id() != body.id() {
            visit(child, source, self_type, &mut found);
            continue;
        }

        let mut inside = body.walk();

        for member in body.children(&mut inside) {
            if declare(member, source, members).is_none() {
                visit(member, source, members.self_type.as_deref(), &mut found);
            }
        }
    }

    found
}

/// Collects the calls, paths and types a piece of syntax mentions. Local variables are left out on purpose: a
/// variable named like a function would make a dependency that is not there.
fn visit(node: Node, source: &str, self_type: Option<&str>, found: &mut Vec<Reference>) {
    match node.kind() {
        "scoped_identifier" | "scoped_type_identifier" => {
            if let Some(path) = path_segments(node, source, self_type) {
                found.push(Reference::Path(path));
            }

            return;
        }
        "type_identifier" => {
            let name = &source[node.byte_range()];

            match (name, self_type) {
                ("Self", Some(own)) => found.push(Reference::Name(own.to_owned())),
                ("Self", None) => {}
                _ => found.push(Reference::Name(name.to_owned())),
            }

            return;
        }
        "call_expression" => {
            if let Some(function) = node.child_by_field_name("function") {
                visit_callee(function, source, self_type, found);
            }

            if let Some(arguments) = node.child_by_field_name("arguments") {
                visit(arguments, source, self_type, found);
            }

            return;
        }
        "macro_invocation" => {
            let mut cursor = node.walk();

            for child in node.children(&mut cursor) {
                if child.kind() == "token_tree" {
                    visit_tokens(child, source, self_type, found);
                }
            }

            return;
        }
        _ => {}
    }

    // The name a declaration gives itself is not a use of it...
    let declared_name = node
        .kind()
        .ends_with("_item")
        .then(|| node.child_by_field_name("name").map(|name| name.id()))
        .flatten();
    let mut cursor = node.walk();

    for child in node.children(&mut cursor) {
        if Some(child.id()) != declared_name {
            visit(child, source, self_type, found);
        }
    }
}

/// The function of a call: a plain name, a path, or a method called on a value.
fn visit_callee(function: Node, source: &str, self_type: Option<&str>, found: &mut Vec<Reference>) {
    match function.kind() {
        "identifier" => found.push(Reference::Name(source[function.byte_range()].to_owned())),
        "generic_function" => {
            if let Some(inner) = function.child_by_field_name("function") {
                visit_callee(inner, source, self_type, found);
            }
        }
        "field_expression" => {
            let value = function.child_by_field_name("value");

            if let Some(field) = function.child_by_field_name("field") {
                found.push(Reference::Method {
                    name: source[field.byte_range()].to_owned(),
                    on_self: value.is_some_and(|value| value.kind() == "self"),
                });
            }

            if let Some(value) = value {
                visit(value, source, self_type, found);
            }
        }
        _ => visit(function, source, self_type, found),
    }
}

/// The calls and paths inside a macro, which the parser leaves as a flat run of tokens: `assert_eq!(total(), 3)`
/// is where most tests call the code they test.
fn visit_tokens(tree: Node, source: &str, self_type: Option<&str>, found: &mut Vec<Reference>) {
    let mut cursor = tree.walk();
    let tokens: Vec<Node> = tree.children(&mut cursor).collect();
    let mut at = 0;

    while at < tokens.len() {
        let token = tokens[at];

        if token.kind() == "token_tree" {
            visit_tokens(token, source, self_type, found);
            at += 1;
            continue;
        }

        if !matches!(token.kind(), "identifier" | "self" | "crate" | "super") {
            at += 1;
            continue;
        }

        let mut segments = vec![source[token.byte_range()].to_owned()];
        let mut end = at + 1;

        while tokens.get(end).is_some_and(|next| next.kind() == "::")
            && tokens
                .get(end + 1)
                .is_some_and(|next| matches!(next.kind(), "identifier" | "self" | "crate" | "super"))
        {
            segments.push(source[tokens[end + 1].byte_range()].to_owned());
            end += 2;
        }

        let is_call = tokens
            .get(end)
            .is_some_and(|next| next.kind() == "token_tree" && source[next.byte_range()].starts_with('('));
        let after_dot = at > 0 && tokens[at - 1].kind() == ".";

        if segments[0] == "Self" {
            match self_type {
                Some(own) => segments[0] = own.to_owned(),
                None => {
                    at = end;
                    continue;
                }
            }
        }

        if after_dot {
            if is_call && segments.len() == 1 {
                found.push(Reference::Method {
                    name: segments.remove(0),
                    on_self: at > 1 && tokens[at - 2].kind() == "self",
                });
            }
        } else if segments.len() > 1 {
            found.push(Reference::Path(segments));
        } else if is_call || segments[0].starts_with(char::is_uppercase) {
            found.push(Reference::Name(segments.remove(0)));
        }

        at = end;
    }
}

/// The segments of a path such as `crate::cart::Cart`, with `Self` replaced by the type it stands for.
fn path_segments(node: Node, source: &str, self_type: Option<&str>) -> Option<Vec<String>> {
    let mut segments = match node.kind() {
        "identifier" | "type_identifier" | "self" | "super" | "crate" => vec![source[node.byte_range()].to_owned()],
        "scoped_identifier" | "scoped_type_identifier" => {
            let mut segments = path_segments(node.child_by_field_name("path")?, source, self_type)?;
            segments.push(source[node.child_by_field_name("name")?.byte_range()].to_owned());

            segments
        }
        "generic_type" | "generic_type_with_turbofish" => {
            return path_segments(node.child_by_field_name("type")?, source, self_type);
        }
        _ => return None,
    };

    if segments[0] == "Self" {
        segments[0] = self_type?.to_owned();
    }

    Some(segments)
}

/// The names the `use` declarations of a file bring in, at any depth of the file.
fn collect_imports(node: Node, source: &str, imports: &mut Vec<Import>) {
    if node.kind() == "use_declaration" {
        if let Some(argument) = node.child_by_field_name("argument") {
            flatten_use(argument, source, &[], imports);
        }

        return;
    }

    let mut cursor = node.walk();

    for child in node.children(&mut cursor) {
        collect_imports(child, source, imports);
    }
}

/// Expands `use a::{b, c::d as e, f::*}` into one import per name.
fn flatten_use(node: Node, source: &str, prefix: &[String], imports: &mut Vec<Import>) {
    let text = |node: Node| source[node.byte_range()].to_owned();
    let extend = |tail: Vec<String>| [prefix.to_vec(), tail].concat();

    match node.kind() {
        "identifier" | "self" | "crate" | "super" | "scoped_identifier" => {
            let Some(tail) = path_segments(node, source, None) else {
                return;
            };
            let mut path = extend(tail);

            // `use a::b::{self}` imports `b` itself...
            if node.kind() == "self" {
                path = prefix.to_vec();
            }

            if let Some(name) = path.last().cloned() {
                imports.push(Import { name, path });
            }
        }
        "use_as_clause" => {
            let (Some(path), Some(alias)) = (node.child_by_field_name("path"), node.child_by_field_name("alias"))
            else {
                return;
            };

            if let Some(tail) = path_segments(path, source, None) {
                imports.push(Import {
                    name: text(alias),
                    path: extend(tail),
                });
            }
        }
        "use_wildcard" => {
            let tail = node
                .named_child(0)
                .and_then(|path| path_segments(path, source, None))
                .unwrap_or_default();

            imports.push(Import {
                name: "*".to_owned(),
                path: extend(tail),
            });
        }
        "scoped_use_list" => {
            let head = node
                .child_by_field_name("path")
                .and_then(|path| path_segments(path, source, None))
                .unwrap_or_default();
            let Some(list) = node.child_by_field_name("list") else {
                return;
            };
            let inner = extend(head);
            let mut cursor = list.walk();

            for item in list.named_children(&mut cursor) {
                flatten_use(item, source, &inner, imports);
            }
        }
        "use_list" => {
            let mut cursor = node.walk();

            for item in node.named_children(&mut cursor) {
                flatten_use(item, source, prefix, imports);
            }
        }
        _ => {}
    }
}
