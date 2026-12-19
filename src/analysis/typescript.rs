//! TypeScript and JavaScript, with or without JSX: functions, classes and their methods, interfaces, types, enums,
//! and the tests of Jest and Vitest.

use std::collections::{HashMap, HashSet};

use tree_sitter::{Node, Parser};

use crate::analysis::language::{Container, Import, Language, Parsed, Reference, Symbol};
use crate::analysis::syntax::{self, child_of_kind, collapse_whitespace, last_line, on_own_line, start_line, text};
use crate::models::SymbolKind;

pub struct TypeScript {
    name: &'static str,
    extensions: &'static [&'static str],
    grammar: Grammar,
}

#[derive(Clone, Copy)]
enum Grammar {
    TypeScript,
    Tsx,
}

pub static TYPESCRIPT: TypeScript = TypeScript {
    name: "typescript",
    extensions: &["ts", "mts", "cts"],
    grammar: Grammar::TypeScript,
};

pub static TSX: TypeScript = TypeScript {
    name: "tsx",
    extensions: &["tsx"],
    grammar: Grammar::Tsx,
};

/// JavaScript is TypeScript without the types, so the TSX grammar reads it, JSX included.
pub static JAVASCRIPT: TypeScript = TypeScript {
    name: "javascript",
    extensions: &["js", "jsx", "mjs", "cjs"],
    grammar: Grammar::Tsx,
};

/// The extensions an import may spell out, which the module path leaves out.
const SOURCE_EXTENSIONS: [&str; 9] = [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs", ".vue"];

/// The script of a Vue component, read by [`TypeScript::parse_component`].
pub struct Script {
    pub parsed: Parsed,
    /// What each name the component's template can use stands for: a symbol of the script, an import, the props
    /// or the emits.
    pub bindings: HashMap<String, Reference>,
}

impl Language for TypeScript {
    fn name(&self) -> &'static str {
        self.name
    }

    fn family(&self) -> &'static str {
        "typescript"
    }

    fn handles(&self, path: &str) -> bool {
        path.rsplit_once('.')
            .is_some_and(|(_, extension)| self.extensions.contains(&extension))
    }

    fn parse(&self, path: &str, source: &str) -> Parsed {
        self.read(path, source, None)
            .map(|script| script.parsed)
            .unwrap_or_default()
    }

    /// The file's path without its extension, as imports write it: `index` stands for its folder.
    fn module_path(&self, path: &str) -> Vec<String> {
        module_segments(path.split('/'))
    }

    fn is_test_file(&self, path: &str) -> bool {
        let file = path.rsplit('/').next().unwrap_or(path);

        file.contains(".test.") || file.contains(".spec.") || path.contains("__tests__/")
    }
}

impl TypeScript {
    /// Reads the `<script>` of the Vue component `component`, given as the component file with everything but the
    /// script blanked out. Its compiler macros (`defineProps`, `defineEmits`), `computed`, `watch` and composable
    /// calls are symbols too, and the reactive values they declare count as uses wherever the script mentions them.
    pub fn parse_component(&self, path: &str, source: &str, component: &str) -> Script {
        self.read(path, source, Some(component)).unwrap_or_else(|| Script {
            parsed: Parsed::default(),
            bindings: HashMap::new(),
        })
    }

    fn read(&self, path: &str, source: &str, component: Option<&str>) -> Option<Script> {
        let grammar = match self.grammar {
            Grammar::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
            Grammar::Tsx => tree_sitter_typescript::LANGUAGE_TSX,
        };
        let mut parser = Parser::new();
        parser.set_language(&grammar.into()).ok()?;
        let tree = parser.parse(source, None)?;

        let root = tree.root_node();
        let imports = imports(root, path, source);
        let mut reader = Reader {
            source,
            in_test_file: self.is_test_file(path),
            imported: imports.iter().map(|import| import.name.clone()).collect(),
            component,
            reactive: HashMap::new(),
        };
        let mut bindings: HashMap<String, Reference> = imports
            .iter()
            .map(|import| (import.name.clone(), Reference::Name(import.name.clone())))
            .collect();

        if component.is_some() {
            for binding in reader.component_bindings(root) {
                if binding.reactive {
                    reader.reactive.insert(binding.name.clone(), binding.reference.clone());
                }

                bindings.insert(binding.name, binding.reference);
            }
        }

        let mut symbols = Vec::new();
        reader.collect(root, &Scope::default(), None, &mut symbols);

        Some(Script {
            parsed: Parsed {
                symbols,
                imports,
                namespace: None,
            },
            bindings,
        })
    }
}

/// Where the symbols of a body live, which decides their names, their paths and what they inherit.
#[derive(Clone, Default)]
struct Scope {
    /// What goes before a member's name: its class (`Cart.`) or the `describe` blocks it is in.
    prefix: String,
    path: Vec<String>,
    /// The class `super` stands for.
    base: Option<Vec<String>>,
    in_test: bool,
    /// What every member uses because of where it is: its class, and what the class extends and implements.
    inherited: Vec<Reference>,
}

struct Declared<'tree> {
    /// The node the symbol's lines and code come from: the whole statement, `export` included.
    span: Node<'tree>,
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
    /// Inside a test file, `describe()`, `it()` and `test()` calls are symbols.
    in_test_file: bool,
    /// The names the file imports, which make `api.load()` a path rather than a method called on a value.
    imported: HashSet<String>,
    /// The Vue component whose `<script>` this is, if it is one.
    component: Option<&'a str>,
    /// In a Vue component, the values its symbols declare (`const total = computed(...)`, the props), which the
    /// rest of the script uses as variables.
    reactive: HashMap<String, Reference>,
}

/// A name the template of a Vue component can use, and what it stands for.
struct Binding {
    name: String,
    reference: Reference,
    /// Whether the script itself uses it as a variable that a symbol declares, as with a `computed`, rather than
    /// only calling it, as with a function.
    reactive: bool,
}

impl Reader<'_> {
    /// Adds the symbols declared directly in `parent` (a file or a body), then the ones nested in them.
    fn collect(&self, parent: Node, scope: &Scope, parent_symbol: Option<usize>, symbols: &mut Vec<Symbol>) {
        let mut cursor = parent.walk();

        for node in parent.named_children(&mut cursor) {
            for declared in self.declare(node, scope) {
                let first = first_line(declared.span);
                let index = symbols.len();
                let context = if declared.body.is_some() {
                    &declared.members
                } else {
                    scope
                };

                let mut references = scope.inherited.clone();
                references.extend(self.own_references(&declared, context));

                symbols.push(Symbol {
                    name: declared.name,
                    kind: declared.kind,
                    lines: first..=last_line(declared.span),
                    parent: parent_symbol,
                    container: declared.body.map(|body| Container {
                        header: first..=start_line(body),
                        closing: last_line(declared.span),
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
    }

    /// The symbols a node declares: usually none or one, but `const a = () => 1, b = () => 2;` declares two.
    /// Code inside function bodies is not a symbol of its own.
    fn declare<'tree>(&self, node: Node<'tree>, scope: &Scope) -> Vec<Declared<'tree>> {
        let inner = match node.kind() {
            "export_statement" => match node.child_by_field_name("declaration") {
                Some(declaration) => declaration,
                None => return Vec::new(),
            },
            _ => node,
        };
        let leaf = || {
            inner
                .child_by_field_name("name")
                .map(|name| text(name, self.source).to_owned())
        };
        let plain = |kind, leaf: String, span| self.plain(kind, leaf, span, scope);

        let declared = match inner.kind() {
            "function_declaration" | "generator_function_declaration" => {
                leaf().map(|leaf| plain(SymbolKind::Function, leaf, node))
            }
            "interface_declaration" => leaf().map(|leaf| plain(SymbolKind::Interface, leaf, node)),
            "type_alias_declaration" => leaf().map(|leaf| plain(SymbolKind::TypeAlias, leaf, node)),
            "enum_declaration" => leaf().map(|leaf| plain(SymbolKind::Enum, leaf, node)),
            "class_declaration" | "abstract_class_declaration" => {
                leaf().map(|leaf| self.class(inner, leaf, node, scope))
            }
            // A method without a body (an overload or an abstract one) is part of its class's lines...
            "method_definition" if inner.child_by_field_name("body").is_some() => {
                leaf().map(|leaf| plain(SymbolKind::Method, leaf, node))
            }
            "public_field_definition" if inner.child_by_field_name("value").is_some_and(is_function) => {
                leaf().map(|leaf| plain(SymbolKind::Method, leaf, node))
            }
            "lexical_declaration" | "variable_declaration" => return self.functions_in(inner, node, scope),
            "expression_statement" if self.component.is_some() && scope.path.is_empty() => self.component_call(node),
            "expression_statement" if self.in_test_file || scope.in_test => self.test_call(node, scope),
            _ => None,
        };

        declared.into_iter().collect()
    }

    fn plain<'tree>(&self, kind: SymbolKind, leaf: String, span: Node<'tree>, scope: &Scope) -> Declared<'tree> {
        Declared {
            span,
            name: format!("{}{leaf}", scope.prefix),
            kind,
            path: [scope.path.clone(), vec![leaf]].concat(),
            is_test: scope.in_test,
            body: None,
            stands_alone: false,
            members: Scope::default(),
        }
    }

    fn class<'tree>(&self, class: Node<'tree>, leaf: String, span: Node<'tree>, scope: &Scope) -> Declared<'tree> {
        let heritage = child_of_kind(class, "class_heritage");
        let base = heritage
            .and_then(|heritage| child_of_kind(heritage, "extends_clause"))
            .and_then(|clause| clause.child_by_field_name("value"))
            .and_then(|value| self.value_path(value, None));

        // The members use the class itself, and what its header says it extends and implements...
        let mut inherited = vec![Reference::Name(leaf.clone())];

        if let Some(heritage) = heritage {
            let mut header = Visitor::new(self, None);
            header.visit(heritage);
            inherited.extend(header.found);
        }

        let path = [scope.path.clone(), vec![leaf.clone()]].concat();

        Declared {
            span,
            name: format!("{}{leaf}", scope.prefix),
            kind: SymbolKind::Class,
            path: path.clone(),
            is_test: scope.in_test,
            body: class.child_by_field_name("body"),
            stands_alone: true,
            members: Scope {
                prefix: format!("{}{leaf}.", scope.prefix),
                path,
                base,
                in_test: scope.in_test,
                inherited,
            },
        }
    }

    /// The functions a `const` or `let` declares: `const total = (cart) => ...`. A declaration with one name is a
    /// symbol as a whole, `export` and all; one with several makes a symbol of each name. At the top of a Vue
    /// component's script, the values of `computed`, the macros and composables are symbols as well.
    fn functions_in<'tree>(&self, declaration: Node<'tree>, span: Node<'tree>, scope: &Scope) -> Vec<Declared<'tree>> {
        let mut cursor = declaration.walk();
        let declarators: Vec<Node> = declaration
            .named_children(&mut cursor)
            .filter(|child| child.kind() == "variable_declarator")
            .collect();
        let alone = declarators.len() == 1;

        declarators
            .into_iter()
            .filter_map(|declarator| {
                let name = declarator.child_by_field_name("name")?;
                let value = declarator.child_by_field_name("value")?;
                let span = if alone { span } else { declarator };

                if is_function(value) {
                    return (name.kind() == "identifier")
                        .then(|| self.plain(SymbolKind::Function, text(name, self.source).to_owned(), span, scope));
                }

                let component = self.component.filter(|_| scope.path.is_empty())?;
                let (kind, call) = component_call(value, self.source)?;
                let path = match kind {
                    SymbolKind::Computed if name.kind() == "identifier" => vec![text(name, self.source).to_owned()],
                    SymbolKind::Computed => return None,
                    SymbolKind::Composable => vec![collapse_whitespace(text(name, self.source))],
                    _ => macro_path(kind, call, component, self.source),
                };

                Some(self.component_symbol(kind, path, span))
            })
            .collect()
    }

    /// A statement at the top of a Vue component's script that is a symbol on its own: `watch(items, ...)`,
    /// `defineEmits([...])` or `useHead(...)`.
    fn component_call<'tree>(&self, statement: Node<'tree>) -> Option<Declared<'tree>> {
        let (kind, call) = component_call(statement.named_child(0)?, self.source)?;
        let component = self.component?;

        let path = match kind {
            SymbolKind::Computed => return None,
            SymbolKind::Composable => vec![format!("{}()", callee_name(call, self.source)?)],
            _ => macro_path(kind, call, component, self.source),
        };

        Some(self.component_symbol(kind, path, statement))
    }

    fn component_symbol<'tree>(&self, kind: SymbolKind, path: Vec<String>, span: Node<'tree>) -> Declared<'tree> {
        Declared {
            span,
            name: path.join("."),
            kind,
            path,
            is_test: false,
            body: None,
            stands_alone: false,
            members: Scope::default(),
        }
    }

    /// The names a Vue component's template can use from its script, and the values the script itself reads
    /// as variables: the props, the emits, `computed` values and what composables return.
    fn component_bindings(&self, root: Node) -> Vec<Binding> {
        let Some(component) = self.component else {
            return Vec::new();
        };
        let props = Reference::Path(vec![component.to_owned(), "props".to_owned()]);
        let emits = Reference::Path(vec![component.to_owned(), "emits".to_owned()]);
        let mut found = vec![
            binding("$props", props.clone(), false),
            binding("$emit", emits.clone(), false),
        ];
        let mut cursor = root.walk();

        for statement in root.named_children(&mut cursor) {
            let statement = match statement.kind() {
                "export_statement" => match statement.child_by_field_name("declaration") {
                    Some(declaration) => declaration,
                    None => continue,
                },
                _ => statement,
            };

            match statement.kind() {
                "function_declaration" | "generator_function_declaration" | "class_declaration" => {
                    if let Some(name) = statement.child_by_field_name("name") {
                        let name = text(name, self.source);
                        found.push(binding(name, Reference::Name(name.to_owned()), false));
                    }
                }
                "lexical_declaration" | "variable_declaration" => {
                    let mut declarators = statement.walk();

                    for declarator in statement.named_children(&mut declarators) {
                        let (Some(name), Some(value)) = (
                            declarator.child_by_field_name("name"),
                            declarator.child_by_field_name("value"),
                        ) else {
                            continue;
                        };
                        let leaf = text(name, self.source);

                        if is_function(value) {
                            found.push(binding(leaf, Reference::Name(leaf.to_owned()), false));
                            continue;
                        }

                        let Some((kind, call)) = component_call(value, self.source) else {
                            continue;
                        };
                        let reference = match kind {
                            SymbolKind::Props => props.clone(),
                            SymbolKind::Emits => emits.clone(),
                            SymbolKind::Computed | SymbolKind::Composable => Reference::Name(collapse_whitespace(leaf)),
                            _ => continue,
                        };

                        for bound in bound_names(name, self.source) {
                            found.push(binding(bound, reference.clone(), true));
                        }

                        if kind == SymbolKind::Props {
                            found.extend(
                                self.prop_names(call, root)
                                    .into_iter()
                                    .map(|prop| binding(&prop, props.clone(), false)),
                            );
                        }
                    }
                }
                "expression_statement" => {
                    let Some((SymbolKind::Props, call)) = statement
                        .named_child(0)
                        .and_then(|value| component_call(value, self.source))
                    else {
                        continue;
                    };

                    found.extend(
                        self.prop_names(call, root)
                            .into_iter()
                            .map(|prop| binding(&prop, props.clone(), false)),
                    );
                }
                _ => {}
            }
        }

        found
    }

    /// The props a `defineProps` call declares, which the template uses by name: from its type (written there or
    /// as an interface or type of the script), its object or its array of names.
    fn prop_names(&self, call: Node, root: Node) -> Vec<String> {
        let call = defining_call(call, self.source).unwrap_or(call);
        let mut names = Vec::new();

        if let Some(declared) = call
            .child_by_field_name("type_arguments")
            .and_then(|arguments| arguments.named_child(0))
        {
            let shape = match declared.kind() {
                "type_identifier" => named_type(root, text(declared, self.source), self.source),
                _ => Some(declared),
            };

            if let Some(shape) = shape {
                let mut cursor = shape.walk();

                for member in shape.named_children(&mut cursor) {
                    if member.kind() == "property_signature"
                        && let Some(name) = member.child_by_field_name("name")
                    {
                        names.push(unquote(text(name, self.source)));
                    }
                }
            }
        }

        if let Some(value) = call
            .child_by_field_name("arguments")
            .and_then(|arguments| arguments.named_child(0))
        {
            let mut cursor = value.walk();

            for member in value.named_children(&mut cursor) {
                match member.kind() {
                    "pair" => names.extend(
                        member
                            .child_by_field_name("key")
                            .map(|key| unquote(text(key, self.source))),
                    ),
                    "shorthand_property_identifier" | "string" => names.push(unquote(text(member, self.source))),
                    _ => {}
                }
            }
        }

        names
    }

    /// A test, `it('adds an item', () => ...)` or `test(...)`, or a `describe(...)` block of them, with the
    /// variants `it.each([...])(...)`, `test.skip(...)` and the like.
    fn test_call<'tree>(&self, statement: Node<'tree>, scope: &Scope) -> Option<Declared<'tree>> {
        let call = statement
            .named_child(0)
            .filter(|call| call.kind() == "call_expression")?;
        let kind = match base_name(call.child_by_field_name("function")?, self.source)? {
            "it" | "test" => SymbolKind::Test,
            "describe" => SymbolKind::TestGroup,
            _ => return None,
        };

        let arguments = call.child_by_field_name("arguments")?;
        let mut cursor = arguments.walk();
        let values: Vec<Node> = arguments.named_children(&mut cursor).collect();

        let description = values
            .first()
            .map(|value| description(*value, self.source))
            .unwrap_or_default();
        let body = values
            .iter()
            .rev()
            .find(|value| is_function(**value))
            .and_then(|callback| callback.child_by_field_name("body"))
            .filter(|body| kind == SymbolKind::TestGroup && body.kind() == "statement_block");

        let name = format!("{}{description}", scope.prefix);
        let path = [scope.path.clone(), vec![description]].concat();

        Some(Declared {
            span: statement,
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

    /// What a symbol's own code uses, with the decorators written above it and without the code of the symbols
    /// nested in it.
    fn own_references(&self, declared: &Declared, context: &Scope) -> Vec<Reference> {
        let mut visitor = Visitor::new(self, context.base.as_deref());

        if let Some(body) = declared.body {
            let mut cursor = body.walk();

            for member in body.named_children(&mut cursor) {
                if !self.declare(member, &declared.members).is_empty() {
                    visitor.skip.push(member.id());
                    visitor.skip.extend(decorators(member).iter().map(Node::id));
                }
            }
        }

        for decorator in decorators(declared.span) {
            visitor.visit(decorator);
        }

        visitor.visit(declared.span);
        visitor.found
    }

    /// The path a value names when it is a class, a module or an import: `Cart`, `api.load`, `super.save`.
    fn value_path(&self, node: Node, base: Option<&[String]>) -> Option<Vec<String>> {
        match node.kind() {
            "identifier" => {
                let name = text(node, self.source);

                (name.starts_with(char::is_uppercase) || self.imported.contains(name)).then(|| vec![name.to_owned()])
            }
            "super" => base.map(<[String]>::to_vec),
            "member_expression" => {
                let mut path = self.value_path(node.child_by_field_name("object")?, base)?;
                path.push(text(node.child_by_field_name("property")?, self.source).to_owned());

                Some(path)
            }
            _ => None,
        }
    }
}

/// Collects the calls, types, classes and components a piece of syntax mentions. Variables are left out on
/// purpose: a variable named like a function would make a dependency that is not there.
struct Visitor<'a> {
    reader: &'a Reader<'a>,
    /// The class `super` stands for.
    base: Option<&'a [String]>,
    /// The nodes of the symbols nested in the one being read, which have references of their own.
    skip: Vec<usize>,
    found: Vec<Reference>,
}

impl<'a> Visitor<'a> {
    fn new(reader: &'a Reader<'a>, base: Option<&'a [String]>) -> Self {
        Self {
            reader,
            base,
            skip: Vec::new(),
            found: Vec::new(),
        }
    }

    fn visit(&mut self, node: Node) {
        if self.skip.contains(&node.id()) {
            return;
        }

        let source = self.reader.source;

        match node.kind() {
            "call_expression" => {
                if let Some(function) = node.child_by_field_name("function") {
                    self.callee(function);
                }

                // `defineProps<Props>()` uses `Props`...
                self.visit_field(node, "type_arguments");
                self.visit_field(node, "arguments");
                return;
            }
            "new_expression" => {
                if let Some(constructor) = node.child_by_field_name("constructor") {
                    self.value(constructor);
                }

                self.visit_field(node, "arguments");
                return;
            }
            "member_expression" => {
                self.value(node);
                return;
            }
            "type_identifier" => {
                self.found.push(Reference::Name(text(node, source).to_owned()));
                return;
            }
            // In a Vue component, the values its symbols declare are used as variables...
            "identifier" | "shorthand_property_identifier" => {
                if let Some(reference) = self.reader.reactive.get(text(node, source)) {
                    self.found.push(reference.clone());
                }

                return;
            }
            "nested_type_identifier" => {
                self.found.push(Reference::Path(
                    text(node, source).split('.').map(str::to_owned).collect(),
                ));
                return;
            }
            // `<Pill tone="x" />` renders the component `Pill`; lowercase tags are HTML...
            "jsx_opening_element" | "jsx_self_closing_element" => {
                let name = node.child_by_field_name("name");

                if let Some(name) = name {
                    self.value(name);
                }

                let mut cursor = node.walk();

                for child in node.named_children(&mut cursor) {
                    if Some(child.id()) != name.map(|name| name.id()) {
                        self.visit(child);
                    }
                }

                return;
            }
            "jsx_closing_element" | "import_statement" => return,
            // `extends Model<Item>`: the class is a value, its type arguments are types...
            "extends_clause" => {
                let value = node.child_by_field_name("value");

                if let Some(value) = value {
                    self.value(value);
                }

                self.visit_field(node, "type_arguments");
                return;
            }
            _ => {}
        }

        // The name a declaration gives itself is not a use of it...
        let declared_name = node
            .kind()
            .ends_with("declaration")
            .then(|| node.child_by_field_name("name").map(|name| name.id()))
            .flatten();
        let mut cursor = node.walk();

        for child in node.named_children(&mut cursor) {
            if Some(child.id()) != declared_name {
                self.visit(child);
            }
        }
    }

    fn visit_field(&mut self, node: Node, field: &str) {
        if let Some(child) = node.child_by_field_name(field) {
            self.visit(child);
        }
    }

    /// The function of a call: a plain name, a path, or a method called on a value.
    fn callee(&mut self, function: Node) {
        let source = self.reader.source;

        match function.kind() {
            "identifier" => {
                let name = text(function, source);
                let reference = self.reader.reactive.get(name).cloned();

                self.found
                    .push(reference.unwrap_or_else(|| Reference::Name(name.to_owned())));
            }
            "member_expression" => {
                if let Some(path) = self.reader.value_path(function, self.base) {
                    self.found.push(Reference::Path(path));
                    return;
                }

                let object = function.child_by_field_name("object");

                if let Some(property) = function.child_by_field_name("property") {
                    self.found.push(Reference::Method {
                        name: text(property, source).to_owned(),
                        on_self: object.is_some_and(|object| object.kind() == "this"),
                    });
                }

                if let Some(object) = object {
                    self.visit(object);
                }
            }
            _ => self.visit(function),
        }
    }

    /// A value that may name a class, a component or an import (`Cart`, `ui.Box`, `Color.Red`); any other value is
    /// only looked into for the calls it makes.
    fn value(&mut self, node: Node) {
        match self.reader.value_path(node, self.base) {
            Some(path) => self.found.push(match <[String; 1]>::try_from(path) {
                Ok([name]) => Reference::Name(name),
                Err(path) => Reference::Path(path),
            }),
            None => match node.kind() {
                "member_expression" => self.visit_field(node, "object"),
                "identifier" | "property_identifier" => {}
                _ => self.visit(node),
            },
        }
    }
}

fn binding(name: &str, reference: Reference, reactive: bool) -> Binding {
    Binding {
        name: name.to_owned(),
        reference,
        reactive,
    }
}

/// What a value at the top of a Vue component's script declares, when it is a call to `computed`, a `watch`, a
/// macro or a composable (`useCart()`), with the call itself.
fn component_call<'tree>(value: Node<'tree>, source: &str) -> Option<(SymbolKind, Node<'tree>)> {
    let call = match value.kind() {
        "await_expression" => value.named_child(0)?,
        _ => value,
    };
    let kind = match callee_name(call, source)? {
        "computed" => SymbolKind::Computed,
        "watch" | "watchEffect" | "watchPostEffect" | "watchSyncEffect" => SymbolKind::Watcher,
        "defineProps" => SymbolKind::Props,
        "withDefaults" if defining_call(call, source).is_some() => SymbolKind::Props,
        "defineEmits" => SymbolKind::Emits,
        name if is_composable(name) => SymbolKind::Composable,
        _ => return None,
    };

    Some((kind, call))
}

/// The name of the function a call calls directly: `computed` in `computed(() => ...)`.
fn callee_name<'a>(call: Node, source: &'a str) -> Option<&'a str> {
    let function = call
        .child_by_field_name("function")
        .filter(|_| call.kind() == "call_expression")?;

    (function.kind() == "identifier").then(|| text(function, source))
}

/// `useCart`, by the convention Vue's composables follow.
fn is_composable(name: &str) -> bool {
    name.strip_prefix("use")
        .and_then(|rest| rest.chars().next())
        .is_some_and(char::is_uppercase)
}

/// The `defineProps(...)` call a `withDefaults(defineProps(...), {...})` wraps.
fn defining_call<'tree>(call: Node<'tree>, source: &str) -> Option<Node<'tree>> {
    let inner = call
        .child_by_field_name("arguments")
        .and_then(|arguments| arguments.named_child(0))?;

    (callee_name(inner, source) == Some("defineProps")).then_some(inner)
}

/// The path of a symbol a Vue component's script declares by calling a macro or `watch`: its props and emits
/// belong to the component (`CartItem.props`), and a watch is named by what it watches (`watch(items)`).
fn macro_path(kind: SymbolKind, call: Node, component: &str, source: &str) -> Vec<String> {
    let component = component.to_owned();

    match kind {
        SymbolKind::Props => vec![component, "props".to_owned()],
        SymbolKind::Emits => vec![component, "emits".to_owned()],
        _ => {
            let function = callee_name(call, source).unwrap_or("watch");
            let watched = call
                .child_by_field_name("arguments")
                .and_then(|arguments| arguments.named_child(0))
                .filter(|_| function == "watch")
                .map(|source_node| collapse_whitespace(text(source_node, source)));

            vec![match watched {
                Some(watched) => format!("{function}({watched})"),
                None => function.to_owned(),
            }]
        }
    }
}

/// The names a declaration binds: `cart` in `const cart = ...`, `items` and `add` in `const { items, add } = ...`.
fn bound_names<'a>(pattern: Node, source: &'a str) -> Vec<&'a str> {
    if matches!(pattern.kind(), "identifier" | "shorthand_property_identifier_pattern") {
        return vec![text(pattern, source)];
    }

    let mut names = Vec::new();
    let mut cursor = pattern.walk();

    for child in pattern.named_children(&mut cursor) {
        // In `{ items: list }`, the key is the composable's and the value is the name bound...
        let child = match child.kind() {
            "pair_pattern" => match child.child_by_field_name("value") {
                Some(value) => value,
                None => continue,
            },
            _ => child,
        };

        names.extend(bound_names(child, source));
    }

    names
}

/// The members of the interface or object type named `name` at the top of the file.
fn named_type<'tree>(root: Node<'tree>, name: &str, source: &str) -> Option<Node<'tree>> {
    let mut cursor = root.walk();

    root.named_children(&mut cursor)
        .map(|statement| match statement.kind() {
            "export_statement" => statement.child_by_field_name("declaration").unwrap_or(statement),
            _ => statement,
        })
        .filter(|declaration| {
            matches!(declaration.kind(), "interface_declaration" | "type_alias_declaration")
                && declaration
                    .child_by_field_name("name")
                    .is_some_and(|declared| text(declared, source) == name)
        })
        .find_map(|declaration| match declaration.kind() {
            "interface_declaration" => declaration.child_by_field_name("body"),
            _ => declaration
                .child_by_field_name("value")
                .filter(|value| value.kind() == "object_type"),
        })
}

fn unquote(text: &str) -> String {
    text.trim_matches(['\'', '"', '`']).to_owned()
}

fn is_function(node: Node) -> bool {
    matches!(
        node.kind(),
        "arrow_function" | "function_expression" | "function" | "generator_function"
    )
}

/// The name a test call starts from: `it` in `it.each([...])('adds %s', ...)`.
fn base_name<'a>(function: Node, source: &'a str) -> Option<&'a str> {
    match function.kind() {
        "identifier" => Some(text(function, source)),
        "member_expression" => base_name(function.child_by_field_name("object")?, source),
        "call_expression" => base_name(function.child_by_field_name("function")?, source),
        _ => None,
    }
}

/// The text of a test's description, without its quotes.
fn description(value: Node, source: &str) -> String {
    let raw = text(value, source);

    match value.kind() {
        "string" | "template_string" => raw.trim_matches(['\'', '"', '`']).to_owned(),
        _ => collapse_whitespace(raw),
    }
}

/// The decorators written right above a class member, which the grammar keeps beside it rather than in it.
fn decorators(node: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut current = node;

    while let Some(previous) = current.prev_named_sibling() {
        match previous.kind() {
            "decorator" => found.push(previous),
            "comment" => {}
            _ => break,
        }

        current = previous;
    }

    found
}

/// The first line of a node, taking in the decorators and the doc comment written right above it.
fn first_line(node: Node) -> u32 {
    syntax::first_line(node, |previous| match previous.kind() {
        "decorator" => true,
        "comment" => on_own_line(previous),
        _ => false,
    })
}

/// The names a file's `import` statements bring in, each with the module it comes from.
fn imports(root: Node, path: &str, source: &str) -> Vec<Import> {
    let mut found = Vec::new();
    let mut cursor = root.walk();

    for statement in root.named_children(&mut cursor) {
        if statement.kind() != "import_statement" {
            continue;
        }

        let (Some(clause), Some(specifier)) = (
            child_of_kind(statement, "import_clause"),
            statement.child_by_field_name("source"),
        ) else {
            continue;
        };

        let specifier_text = text(specifier, source).trim_matches(['\'', '"']);
        let module = resolve_specifier(path, specifier_text);
        let mut inner = clause.walk();

        for part in clause.named_children(&mut inner) {
            match part.kind() {
                // A default import is taken to be the symbol of the same name, as is the convention, except
                // that a Vue file's is always its component...
                "identifier" => {
                    let name = text(part, source).to_owned();
                    let real = match module.last() {
                        Some(component) if specifier_text.ends_with(".vue") => component.clone(),
                        _ => name.clone(),
                    };
                    let path = [module.clone(), vec![real]].concat();

                    found.push(Import { name, path });
                }
                "namespace_import" => {
                    if let Some(alias) = child_of_kind(part, "identifier") {
                        found.push(Import {
                            name: text(alias, source).to_owned(),
                            path: module.clone(),
                        });
                    }
                }
                "named_imports" => {
                    let mut specifiers = part.walk();

                    for specifier in part.named_children(&mut specifiers) {
                        let Some(name) = specifier.child_by_field_name("name") else {
                            continue;
                        };
                        let local = specifier.child_by_field_name("alias").unwrap_or(name);

                        found.push(Import {
                            name: text(local, source).to_owned(),
                            path: [module.clone(), vec![text(name, source).to_owned()]].concat(),
                        });
                    }
                }
                _ => {}
            }
        }
    }

    found
}

/// The module an import points at. A relative one (`../steps`) is resolved against the importing file; an alias
/// (`@/steps`) or a package keeps what it spells, which still matches the end of a module's path.
fn resolve_specifier(file: &str, specifier: &str) -> Vec<String> {
    let alias = ["@/", "~/", "#/"]
        .iter()
        .find_map(|prefix| specifier.strip_prefix(prefix));

    if let Some(rest) = alias {
        return module_segments(rest.split('/'));
    }

    if !specifier.starts_with('.') {
        return module_segments(specifier.split('/'));
    }

    let mut segments: Vec<&str> = file.split('/').collect();
    segments.pop();

    for part in specifier.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                segments.pop();
            }
            part => segments.push(part),
        }
    }

    module_segments(segments.into_iter())
}

/// Module path segments without the file's extension, with `index` standing for its folder.
fn module_segments<'a>(parts: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut segments: Vec<String> = parts.map(str::to_owned).collect();

    if let Some(last) = segments.last_mut() {
        let trimmed = SOURCE_EXTENSIONS
            .iter()
            .find_map(|extension| last.strip_suffix(extension))
            .map(|stem| stem.strip_suffix(".d").unwrap_or(stem).to_owned());

        if let Some(stem) = trimmed {
            *last = stem;
        }
    }

    if segments.last().is_some_and(|last| last == "index") {
        segments.pop();
    }

    segments
}
