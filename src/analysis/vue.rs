//! Vue single-file components: the `<script>` is read as TypeScript, with Vue's own declarations as symbols, and
//! the `<template>` is one symbol that uses what it renders. A `<style>` has no symbols, so its changes are blocks.

use std::collections::HashMap;
use std::ops::Range;

use tree_sitter::{Node, Parser};

use crate::analysis::language::{Language, Parsed, Reference, Symbol};
use crate::analysis::syntax::{child_of_kind, last_line, start_line, text};
use crate::analysis::typescript::{JAVASCRIPT, Script, TSX, TYPESCRIPT, TypeScript};
use crate::models::SymbolKind;

pub struct Vue;

impl Language for Vue {
    fn name(&self) -> &'static str {
        "vue"
    }

    /// A component's script imports TypeScript and JavaScript, and they import components.
    fn family(&self) -> &'static str {
        "typescript"
    }

    fn handles(&self, path: &str) -> bool {
        path.ends_with(".vue")
    }

    fn parse(&self, path: &str, source: &str) -> Parsed {
        let mut parser = Parser::new();

        if parser.set_language(&tree_sitter_html::LANGUAGE.into()).is_err() {
            return Parsed::default();
        }

        let Some(tree) = parser.parse(source, None) else {
            return Parsed::default();
        };

        let blocks = Blocks::of(tree.root_node(), source);
        let component = component_name(path);

        // The script is read in place, with the rest of the file blanked out, so its lines are the file's...
        let Script { mut parsed, bindings } =
            blocks
                .script_language
                .parse_component(path, &blank_outside(source, &blocks.scripts), &component);

        if let Some(template) = blocks.template {
            let imported: Vec<&str> = parsed.imports.iter().map(|import| import.name.as_str()).collect();
            let references = TemplateReader::new(source, &bindings, &imported).read(template);

            parsed.symbols.push(Symbol {
                name: format!("{component} <template>"),
                kind: SymbolKind::VueTemplate,
                lines: start_line(template)..=last_line(template),
                parent: None,
                container: None,
                // Under the component, beside its props and emits: nothing has the component's own path, which
                // would make every use of its props fall back to it...
                path: vec![component, "template".to_owned()],
                references,
                is_test: false,
            });
        }

        parsed
    }

    fn module_path(&self, path: &str) -> Vec<String> {
        TYPESCRIPT.module_path(path)
    }

    fn is_test_file(&self, _path: &str) -> bool {
        false
    }
}

/// The blocks of a component file that the analysis reads.
struct Blocks<'tree> {
    /// The code of each `<script>`: a component may have a plain one beside its `<script setup>`.
    scripts: Vec<Range<usize>>,
    script_language: &'static TypeScript,
    template: Option<Node<'tree>>,
}

impl<'tree> Blocks<'tree> {
    fn of(root: Node<'tree>, source: &str) -> Self {
        let mut blocks = Self {
            scripts: Vec::new(),
            script_language: &JAVASCRIPT,
            template: None,
        };
        let mut cursor = root.walk();

        for node in root.named_children(&mut cursor) {
            match node.kind() {
                "script_element" => {
                    if let Some(code) = child_of_kind(node, "raw_text") {
                        blocks.scripts.push(code.byte_range());
                    }

                    match attribute(node, "lang", source).as_deref() {
                        Some("ts") => blocks.script_language = &TYPESCRIPT,
                        Some("tsx") => blocks.script_language = &TSX,
                        _ => {}
                    }
                }
                "element" if blocks.template.is_none() && tag_name(node, source) == Some("template") => {
                    blocks.template = Some(node);
                }
                _ => {}
            }
        }

        blocks
    }
}

/// Collects what a template uses: the components it renders and the names of the script its expressions mention.
struct TemplateReader<'a> {
    source: &'a str,
    bindings: &'a HashMap<String, Reference>,
    imported: &'a [&'a str],
    expressions: Parser,
    found: Vec<Reference>,
}

impl<'a> TemplateReader<'a> {
    fn new(source: &'a str, bindings: &'a HashMap<String, Reference>, imported: &'a [&'a str]) -> Self {
        let mut expressions = Parser::new();
        expressions
            .set_language(&tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into())
            .expect("the TypeScript grammar loads");

        Self {
            source,
            bindings,
            imported,
            expressions,
            found: Vec::new(),
        }
    }

    fn read(mut self, template: Node) -> Vec<Reference> {
        self.visit(template);

        // Interpolations are text to the HTML grammar, which a `<` in them can even break...
        for expression in interpolations(text(template, self.source)) {
            self.expression(expression, true);
        }

        self.found
    }

    fn visit(&mut self, node: Node) {
        if matches!(node.kind(), "start_tag" | "self_closing_tag") {
            self.tag(node);
        }

        let mut cursor = node.walk();

        for child in node.named_children(&mut cursor) {
            self.visit(child);
        }
    }

    fn tag(&mut self, tag: Node) {
        if let Some(name) = child_of_kind(tag, "tag_name") {
            self.component(text(name, self.source));
        }

        let mut cursor = tag.walk();

        for attribute in tag.named_children(&mut cursor) {
            let name = child_of_kind(attribute, "attribute_name").map(|name| text(name, self.source));
            let value = child_of_kind(attribute, "quoted_attribute_value")
                .and_then(|quoted| child_of_kind(quoted, "attribute_value"))
                .or_else(|| child_of_kind(attribute, "attribute_value"))
                .map(|value| text(value, self.source));

            if let (Some(name), Some(value)) = (name, value) {
                self.directive(name, value);
            }
        }
    }

    /// `<CartItem>` or `<cart-item>` renders the imported component `CartItem`, and so depends on its props, its
    /// emits and its own template: the contract the parent's template has to keep.
    fn component(&mut self, tag: &str) {
        let pascal = pascal_case(tag);
        let Some(name) = [tag, pascal.as_str()]
            .into_iter()
            .find(|name| self.imported.contains(name))
        else {
            return;
        };

        for part in ["props", "emits", "template"] {
            self.found.push(Reference::Path(vec![name.to_owned(), part.to_owned()]));
        }
    }

    /// The expression of a directive (`:item="item"`, `@remove="onRemove"`, `v-if="total > 0"`). The values of
    /// plain attributes are text, and those of slots declare names rather than use them.
    fn directive(&mut self, name: &str, value: &str) {
        if name == "v-for" {
            let list = [" in ", " of "]
                .iter()
                .find_map(|separator| value.split_once(separator))
                .map_or(value, |(_, list)| list);

            self.expression(list, true);
        } else if name.starts_with([':', '.']) || name.starts_with("v-bind") {
            self.expression(value, true);
        } else if name.starts_with('@') || name.starts_with("v-on") {
            // A handler may be statements, as in `count++; save()`...
            self.expression(value, false);
        } else if name.starts_with("v-") && !name.starts_with("v-slot") {
            self.expression(value, true);
        }
    }

    fn expression(&mut self, code: &str, is_value: bool) {
        let wrapped = format!("({code})");
        let tree = match self.expressions.parse(&wrapped, None) {
            Some(tree) if is_value && !tree.root_node().has_error() => Some((tree, wrapped)),
            _ => self.expressions.parse(code, None).map(|tree| (tree, code.to_owned())),
        };

        if let Some((tree, code)) = tree {
            self.names(tree.root_node(), &code);
        }
    }

    /// The names an expression mentions that the script declares; the others are the template's own variables
    /// (`item` in `v-for="item in items"`) or globals.
    fn names(&mut self, node: Node, code: &str) {
        if matches!(node.kind(), "identifier" | "shorthand_property_identifier")
            && let Some(reference) = self.bindings.get(text(node, code))
        {
            self.found.push(reference.clone());
        }

        let mut cursor = node.walk();

        for child in node.named_children(&mut cursor) {
            self.names(child, code);
        }
    }
}

/// The name a component goes by: its file's name, or its folder's for an `index.vue`.
fn component_name(path: &str) -> String {
    let mut segments = path.trim_end_matches(".vue").rsplit('/');
    let name = segments.next().unwrap_or(path);

    match name {
        "index" => segments.next().unwrap_or(name).to_owned(),
        _ => name.to_owned(),
    }
}

/// `cart-item` as a component's name, `CartItem`.
fn pascal_case(tag: &str) -> String {
    tag.split('-')
        .map(|part| {
            let mut chars = part.chars();

            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

/// The source with every character outside `kept` turned into a space, line breaks aside, so that what is kept
/// stays on its lines and at its columns.
fn blank_outside(source: &str, kept: &[Range<usize>]) -> String {
    source
        .char_indices()
        .map(|(index, character)| {
            if character == '\n' || kept.iter().any(|range| range.contains(&index)) {
                character.to_string()
            } else {
                " ".repeat(character.len_utf8())
            }
        })
        .collect()
}

/// The expressions of the `{{ ... }}` interpolations in a template's text.
fn interpolations(template: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = template;

    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            break;
        };

        found.push(&after[..end]);
        rest = &after[end + 2..];
    }

    found
}

fn tag_name<'a>(element: Node, source: &'a str) -> Option<&'a str> {
    let tag = child_of_kind(element, "start_tag")?;

    child_of_kind(tag, "tag_name").map(|name| text(name, source))
}

/// The value of an attribute of an element's opening tag: `ts` for `<script setup lang="ts">`.
fn attribute(element: Node, name: &str, source: &str) -> Option<String> {
    let tag = child_of_kind(element, "start_tag")?;
    let mut cursor = tag.walk();

    tag.named_children(&mut cursor)
        .filter(|attribute| attribute.kind() == "attribute")
        .find(|attribute| child_of_kind(*attribute, "attribute_name").is_some_and(|key| text(key, source) == name))
        .and_then(|attribute| {
            let value = child_of_kind(attribute, "quoted_attribute_value")
                .and_then(|quoted| child_of_kind(quoted, "attribute_value"))
                .or_else(|| child_of_kind(attribute, "attribute_value"))?;

            Some(text(value, source).to_owned())
        })
}
