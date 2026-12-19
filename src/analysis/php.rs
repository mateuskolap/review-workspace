//! PHP: functions, classes, interfaces, traits, enums and their methods, and the tests of PHPUnit and Pest.

use tree_sitter::{Node, Parser};

use crate::analysis::language::{Container, Import, Language, Parsed, Reference, Symbol};
use crate::analysis::syntax::{self, last_line, on_own_line, start_line, text};
use crate::models::SymbolKind;

pub struct Php;

impl Language for Php {
    fn name(&self) -> &'static str {
        "php"
    }

    /// Blade templates end in `.php` too, but they are HTML with directives, not PHP code.
    fn handles(&self, path: &str) -> bool {
        path.ends_with(".php") && !path.ends_with(".blade.php")
    }

    fn parse(&self, path: &str, source: &str) -> Parsed {
        let mut parser = Parser::new();

        if parser.set_language(&tree_sitter_php::LANGUAGE_PHP.into()).is_err() {
            return Parsed::default();
        }

        let Some(tree) = parser.parse(source, None) else {
            return Parsed::default();
        };

        let root = tree.root_node();
        let reader = Reader {
            source,
            in_test_file: self.is_test_file(path),
        };
        let mut symbols = Vec::new();
        let mut imports = Vec::new();

        reader.collect(root, &Scope::default(), None, &mut symbols);
        collect_imports(root, source, &mut imports);

        Parsed {
            symbols,
            imports,
            namespace: namespace(root, source),
        }
    }

    /// A PHP file's module is the namespace it declares, not its path: without one, it is the global namespace.
    fn module_path(&self, _path: &str) -> Vec<String> {
        Vec::new()
    }

    fn is_test_file(&self, path: &str) -> bool {
        path.starts_with("tests/") || path.contains("/tests/") || path.ends_with("Test.php")
    }
}

/// Where the symbols of a body live, which decides their names, their paths and what they inherit.
#[derive(Clone, Default)]
struct Scope {
    /// What goes before a member's name: its class (`Cart::`) or the `describe` blocks it is in.
    prefix: String,
    path: Vec<String>,
    /// The class `self` and `static` stand for.
    class: Option<String>,
    /// The class `parent` stands for.
    parent_class: Option<Vec<String>>,
    in_test: bool,
    /// What every member uses because of where it is: its class, and what the class extends and implements.
    inherited: Vec<Reference>,
}

struct Declared<'tree> {
    name: String,
    kind: SymbolKind,
    path: Vec<String>,
    is_test: bool,
    /// The node that holds the symbol's members, for a container.
    body: Option<Node<'tree>>,
    stands_alone: bool,
    /// The scope of the symbol's body, for the ones that have one.
    members: Scope,
}

struct Reader<'a> {
    source: &'a str,
    /// Inside a test file, `test()`, `it()` and `describe()` calls are symbols, as Pest writes its tests.
    in_test_file: bool,
}

impl Reader<'_> {
    /// Adds the symbols declared directly in `parent` (a file or a body), then the ones nested in them.
    fn collect(&self, parent: Node, scope: &Scope, parent_symbol: Option<usize>, symbols: &mut Vec<Symbol>) {
        let mut cursor = parent.walk();

        for node in parent.named_children(&mut cursor) {
            // A `namespace App { ... }` block only says where its contents live...
            if node.kind() == "namespace_definition" {
                if let Some(body) = node.child_by_field_name("body") {
                    self.collect(body, scope, parent_symbol, symbols);
                }

                continue;
            }

            let Some(declared) = self.declare(node, scope) else {
                continue;
            };

            let first = first_line(node);
            let index = symbols.len();
            let context = if declared.body.is_some() {
                &declared.members
            } else {
                scope
            };

            let mut references = scope.inherited.clone();
            references.extend(self.own_references(node, declared.body, &declared.members, context));

            symbols.push(Symbol {
                name: declared.name,
                kind: declared.kind,
                lines: first..=last_line(node),
                parent: parent_symbol,
                container: declared.body.map(|body| Container {
                    header: first..=start_line(body),
                    closing: last_line(node),
                    stands_alone: declared.stands_alone,
                }),
                path: declared.path,
                references,
                is_test: declared.is_test,
            });

            if let Some(body) = declared.body {
                self.collect(body, &declared.members, Some(index), symbols);
            }
        }
    }

    /// The symbol a node declares, if it is one. Code inside function bodies is not a symbol of its own.
    fn declare<'tree>(&self, node: Node<'tree>, scope: &Scope) -> Option<Declared<'tree>> {
        let leaf = || {
            node.child_by_field_name("name")
                .map(|name| text(name, self.source).to_owned())
        };
        let path_of = |leaf: &str| [scope.path.clone(), vec![leaf.to_owned()]].concat();
        let plain = |kind, leaf: String| Declared {
            name: format!("{}{leaf}", scope.prefix),
            kind,
            path: path_of(&leaf),
            is_test: scope.in_test,
            body: None,
            stands_alone: false,
            members: Scope::default(),
        };

        match node.kind() {
            "function_definition" => Some(plain(SymbolKind::Function, leaf()?)),
            // An abstract method or an interface's signature has no code: it is part of its type's lines...
            "method_declaration" if node.child_by_field_name("body").is_some() => {
                Some(plain(SymbolKind::Method, leaf()?))
            }
            "interface_declaration" => Some(plain(SymbolKind::Interface, leaf()?)),
            "class_declaration" | "trait_declaration" | "enum_declaration" => {
                let leaf = leaf()?;
                let kind = match node.kind() {
                    "class_declaration" => SymbolKind::Class,
                    "trait_declaration" => SymbolKind::Trait,
                    _ => SymbolKind::Enum,
                };
                let body = node.child_by_field_name("body");
                let parent_class = child_of_kind(node, "base_clause")
                    .and_then(|clause| clause.named_child(0))
                    .map(|name| segments(name, self.source));

                // The members use the class itself, what its header says it extends and implements, and the traits
                // it uses, whose methods `$this` calls...
                let mut inherited = vec![Reference::Name(leaf.clone())];
                let mut header = Visitor::new(self.source, Some(&leaf), parent_class.as_deref());

                for clause in ["base_clause", "class_interface_clause"] {
                    if let Some(clause) = child_of_kind(node, clause) {
                        header.visit(clause);
                    }
                }

                if let Some(body) = body {
                    let mut cursor = body.walk();

                    for traits in body
                        .named_children(&mut cursor)
                        .filter(|child| child.kind() == "use_declaration")
                    {
                        header.visit(traits);
                    }
                }

                inherited.extend(header.found);

                Some(Declared {
                    name: format!("{}{leaf}", scope.prefix),
                    kind,
                    path: path_of(&leaf),
                    is_test: scope.in_test,
                    body,
                    stands_alone: true,
                    members: Scope {
                        prefix: format!("{}{leaf}::", scope.prefix),
                        path: path_of(&leaf),
                        class: Some(leaf),
                        parent_class,
                        in_test: scope.in_test,
                        inherited,
                    },
                })
            }
            "expression_statement" if self.in_test_file || scope.in_test => self.test_call(node, scope),
            _ => None,
        }
    }

    /// A Pest test, `test('adds an item', fn () => ...)` or `it(...)`, or a `describe(...)` block of them.
    fn test_call<'tree>(&self, statement: Node<'tree>, scope: &Scope) -> Option<Declared<'tree>> {
        let mut call = statement.named_child(0)?;

        // `it(...)->skip()` and `test(...)->with([...])` chain options onto the test...
        while matches!(
            call.kind(),
            "member_call_expression" | "nullsafe_member_call_expression"
        ) {
            call = call.child_by_field_name("object")?;
        }

        if call.kind() != "function_call_expression" {
            return None;
        }

        let function = text(call.child_by_field_name("function")?, self.source);
        let kind = match function {
            "test" | "it" => SymbolKind::Test,
            "describe" => SymbolKind::TestGroup,
            _ => return None,
        };

        let arguments = call.child_by_field_name("arguments")?;
        let mut cursor = arguments.walk();
        let values: Vec<Node> = arguments
            .named_children(&mut cursor)
            .filter_map(|argument| argument.named_child(0))
            .collect();

        let description = values
            .first()
            .map(|value| description(value, self.source))
            .unwrap_or_default();
        let callback = values
            .iter()
            .find(|value| matches!(value.kind(), "anonymous_function" | "arrow_function"));
        let body = callback
            .and_then(|callback| callback.child_by_field_name("body"))
            .filter(|body| kind == SymbolKind::TestGroup && body.kind() == "compound_statement");

        let name = format!("{}{description}", scope.prefix);
        let path = [scope.path.clone(), vec![description]].concat();

        Some(Declared {
            members: Scope {
                prefix: format!("{name} › "),
                path: path.clone(),
                in_test: true,
                ..Scope::default()
            },
            name,
            kind,
            path,
            is_test: true,
            body,
            stands_alone: false,
        })
    }

    /// What a symbol's own code uses, without the code of the symbols nested in it.
    fn own_references(&self, node: Node, body: Option<Node>, members: &Scope, context: &Scope) -> Vec<Reference> {
        let mut visitor = Visitor::new(self.source, context.class.as_deref(), context.parent_class.as_deref());

        if let Some(body) = body {
            let mut cursor = body.walk();

            visitor.skip = body
                .named_children(&mut cursor)
                .filter(|member| self.declare(*member, members).is_some())
                .map(|member| member.id())
                .collect();
        }

        visitor.visit(node);
        visitor.found
    }
}

/// Collects the calls, types and class names a piece of syntax mentions. Variables are left out: `$cart` says
/// nothing about which code it holds.
struct Visitor<'a> {
    source: &'a str,
    /// The class `self` and `static` stand for.
    class: Option<&'a str>,
    /// The class `parent` stands for.
    parent_class: Option<&'a [String]>,
    /// The nodes of the symbols nested in the one being read, which have references of their own.
    skip: Vec<usize>,
    found: Vec<Reference>,
}

impl<'a> Visitor<'a> {
    fn new(source: &'a str, class: Option<&'a str>, parent_class: Option<&'a [String]>) -> Self {
        Self {
            source,
            class,
            parent_class,
            skip: Vec::new(),
            found: Vec::new(),
        }
    }

    fn visit(&mut self, node: Node) {
        if self.skip.contains(&node.id()) {
            return;
        }

        match node.kind() {
            "function_call_expression" => {
                if let Some(function) = node.child_by_field_name("function") {
                    self.class_name(function);
                }

                self.visit_field(node, "arguments");
                return;
            }
            // `Cart::find()`, `Status::Active`, `Cart::class`, `Cart::$count`...
            "scoped_call_expression" | "class_constant_access_expression" | "scoped_property_access_expression" => {
                let scope = node.child_by_field_name("scope").or_else(|| node.named_child(0));
                let member = node.child_by_field_name("name").or_else(|| node.named_child(1));

                if let Some(mut path) = scope.and_then(|scope| self.scope_path(scope)) {
                    match member.filter(|member| member.kind() == "name") {
                        Some(member) => path.push(text(member, self.source).to_owned()),
                        None if path.len() == 1 => {
                            self.found.push(Reference::Name(path.remove(0)));
                            self.visit_field(node, "arguments");
                            return;
                        }
                        None => {}
                    }

                    self.found.push(Reference::Path(path));
                }

                self.visit_field(node, "arguments");
                return;
            }
            "member_call_expression" | "nullsafe_member_call_expression" => {
                let object = node.child_by_field_name("object");

                if let Some(name) = node.child_by_field_name("name").filter(|name| name.kind() == "name") {
                    self.found.push(Reference::Method {
                        name: text(name, self.source).to_owned(),
                        on_self: object.is_some_and(|object| text(object, self.source) == "$this"),
                    });
                }

                if let Some(object) = object {
                    self.visit(object);
                }

                self.visit_field(node, "arguments");
                return;
            }
            // Places where a bare name is a class: `new Cart`, `Item $item`, `extends Model`, `use HasFactory;`...
            "object_creation_expression"
            | "named_type"
            | "base_clause"
            | "class_interface_clause"
            | "use_declaration"
            | "attribute" => {
                let mut cursor = node.walk();

                for child in node.named_children(&mut cursor) {
                    if !self.class_name(child) {
                        self.visit(child);
                    }
                }

                return;
            }
            "binary_expression" => {
                let is_instanceof = node
                    .child_by_field_name("operator")
                    .is_some_and(|operator| text(operator, self.source) == "instanceof");

                if is_instanceof && let Some(right) = node.child_by_field_name("right") {
                    self.class_name(right);
                }
            }
            "namespace_use_declaration" | "namespace_definition" => return,
            _ => {}
        }

        let mut cursor = node.walk();

        for child in node.named_children(&mut cursor) {
            self.visit(child);
        }
    }

    fn visit_field(&mut self, node: Node, field: &str) {
        if let Some(child) = node.child_by_field_name(field) {
            self.visit(child);
        }
    }

    /// Records a node that names a class or a function (`Cart`, `App\Models\Cart`, `self`), and says whether it was
    /// one.
    fn class_name(&mut self, node: Node) -> bool {
        let Some(path) = self.scope_path(node) else {
            return matches!(node.kind(), "name" | "qualified_name" | "relative_scope");
        };

        self.found.push(match <[String; 1]>::try_from(path) {
            Ok([name]) => Reference::Name(name),
            Err(path) => Reference::Path(path),
        });

        true
    }

    /// The path a name stands for, with `self`, `static` and `parent` replaced by the classes they mean.
    fn scope_path(&self, node: Node) -> Option<Vec<String>> {
        match node.kind() {
            "name" | "relative_scope" => match text(node, self.source) {
                "self" | "static" => self.class.map(|class| vec![class.to_owned()]),
                "parent" => self.parent_class.map(<[String]>::to_vec),
                name => Some(vec![name.to_owned()]),
            },
            "qualified_name" => Some(segments(node, self.source)),
            _ => None,
        }
    }
}

/// The names of a qualified name, without its backslashes: `\App\Models\Cart` is `App`, `Models`, `Cart`.
fn segments(node: Node, source: &str) -> Vec<String> {
    if node.kind() == "name" {
        return vec![text(node, source).to_owned()];
    }

    let mut found = Vec::new();
    let mut cursor = node.walk();

    for child in node.named_children(&mut cursor) {
        found.extend(segments(child, source));
    }

    found
}

fn child_of_kind<'tree>(node: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    let mut cursor = node.walk();

    node.named_children(&mut cursor).find(|child| child.kind() == kind)
}

/// The text of a test's description, without its quotes.
fn description(value: &Node, source: &str) -> String {
    let raw = text(*value, source);

    match value.kind() {
        "string" | "encapsed_string" => raw.trim_matches(['\'', '"']).to_owned(),
        _ => syntax::collapse_whitespace(raw),
    }
}

/// The first line of a node, taking in the doc comment written right above it. Attributes are part of the node.
fn first_line(node: Node) -> u32 {
    syntax::first_line(node, |previous| previous.kind() == "comment" && on_own_line(previous))
}

/// The namespace a file declares, if any.
fn namespace(root: Node, source: &str) -> Option<Vec<String>> {
    let definition = child_of_kind(root, "namespace_definition")?;

    Some(segments(definition.child_by_field_name("name")?, source))
}

/// The names the `use` declarations of a file bring in: `use App\Models\{Cart, Item as Line};`.
fn collect_imports(node: Node, source: &str, imports: &mut Vec<Import>) {
    let mut cursor = node.walk();

    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "namespace_use_declaration" => use_declaration(child, source, imports),
            "namespace_definition" | "compound_statement" => collect_imports(child, source, imports),
            _ => {}
        }
    }
}

fn use_declaration(declaration: Node, source: &str, imports: &mut Vec<Import>) {
    let prefix = child_of_kind(declaration, "namespace_name")
        .map(|prefix| segments(prefix, source))
        .unwrap_or_default();
    let clauses: Vec<Node> = match child_of_kind(declaration, "namespace_use_group") {
        Some(group) => {
            let mut cursor = group.walk();

            group.named_children(&mut cursor).collect()
        }
        None => {
            let mut cursor = declaration.walk();

            declaration.named_children(&mut cursor).collect()
        }
    };

    for clause in clauses
        .into_iter()
        .filter(|clause| clause.kind() == "namespace_use_clause")
    {
        let Some(imported) = clause.named_child(0) else {
            continue;
        };

        let path = [prefix.clone(), segments(imported, source)].concat();
        let name = clause
            .child_by_field_name("alias")
            .map(|alias| text(alias, source).to_owned())
            .or_else(|| path.last().cloned());

        if let Some(name) = name {
            imports.push(Import { name, path });
        }
    }
}
