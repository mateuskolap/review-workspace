//! Helpers for reading tree-sitter trees that every language needs.

use tree_sitter::Node;

/// The first line of a node, taking in what is written right above it and belongs to it, such as attributes,
/// decorators and doc comments: the siblings `attached` accepts, with no blank line between them.
pub fn first_line(node: Node, attached: impl Fn(Node) -> bool) -> u32 {
    let mut first = node.start_position().row;
    let mut current = node;

    while let Some(previous) = current.prev_sibling() {
        if !attached(previous) || last_row(previous) + 1 < first {
            break;
        }

        first = previous.start_position().row;
        current = previous;
    }

    first as u32 + 1
}

/// A comment that starts its own line, as opposed to one trailing code.
pub fn on_own_line(comment: Node) -> bool {
    comment
        .prev_sibling()
        .is_none_or(|previous| last_row(previous) < comment.start_position().row)
}

pub fn last_line(node: Node) -> u32 {
    last_row(node) as u32 + 1
}

/// The 0-based row of a node's last character, ignoring a trailing newline some tokens swallow.
pub fn last_row(node: Node) -> usize {
    let end = node.end_position();

    if end.column == 0 && end.row > node.start_position().row {
        end.row - 1
    } else {
        end.row
    }
}

pub fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn text<'a>(node: Node, source: &'a str) -> &'a str {
    &source[node.byte_range()]
}

/// The 1-based line a node starts on.
pub fn start_line(node: Node) -> u32 {
    node.start_position().row as u32 + 1
}

/// The first named child of a node that is of the given kind.
pub fn child_of_kind<'tree>(node: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    let mut cursor = node.walk();

    node.named_children(&mut cursor).find(|child| child.kind() == kind)
}
