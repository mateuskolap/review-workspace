//! Reads the symbols of a file of which only pieces are known, as in a patch. A parser needs whole code, so what is
//! missing around each piece is filled in: the declaration it sits in, which the hunk's header tells, and the brackets
//! that open before it or close after it. Each piece is read on its own, so one that doesn't parse leaves the others alone.

use std::ops::Range;

use crate::analysis::language::{Container, Import, Language, Parsed, Reference, Symbol};
use crate::analysis::typescript::TYPESCRIPT;
use crate::git::patch::KnownLines;

/// Stands for the type of a method whose declaration is known and whose type isn't.
const UNKNOWN_TYPE: &str = "UnknownType__";

/// Where git cuts the declaration in a hunk's header.
const HEADING_LENGTH: usize = 80;

/// How wide a tab counts, against spaces.
const TAB: usize = 4;

/// The symbols of a version of a file, from what is known of it.
pub fn parse(language: &dyn Language, path: &str, known: &KnownLines) -> Parsed {
    if let Some(text) = known.text() {
        return language.parse(path, &text);
    }

    if language.name() == "vue" {
        return language.parse(path, &component(path, known));
    }

    let mut repair = Repair::new(language, path, known);
    let mut file = Parsed::default();

    for stretch in stretches(known) {
        let piece = repair.piece(stretch.clone());
        let imports = if stretch.start > 0 {
            imports(language, known)
        } else {
            String::new()
        };
        let read = |hidden: &[Body]| language.parse(path, &format!("{imports}{}", piece.text(hidden)));
        let mut parsed = read(&[]);

        // A declaration may not survive a body that starts or ends halfway, and it says more than what the body uses...
        let missing = |parsed: &Parsed| piece.bodies.iter().filter(|body| !piece.shows(body, parsed)).count();

        for hidden in 1..=piece.bodies.len() {
            for bodies in piece.bodies.windows(hidden) {
                if missing(&parsed) > 0 {
                    let without = read(bodies);

                    if missing(&without) < missing(&parsed) {
                        parsed = without;
                    }
                }
            }
        }

        // The piece has a line before its own, where what is missing goes...
        merge(
            &mut file,
            without_unknown_types(parsed),
            stretch.start.saturating_sub(1) as u32,
        );
    }

    file
}

/// What the first lines of the file import, on one line: it tells what the names in the rest of the file are.
fn imports(language: &dyn Language, known: &KnownLines) -> String {
    let start = match language.name() {
        "php" => "use ",
        "rust" => return String::new(),
        _ => "import ",
    };
    let tag = if start == "use " { "<?php " } else { "" };
    let whole = known
        .lines
        .iter()
        .flatten()
        .filter(|line| line.starts_with(start) && line.ends_with(';'));

    std::iter::once(tag).chain(whole.map(String::as_str)).collect()
}

/// Adds the symbols of a piece to the ones of the file, `offset` lines further. What the piece only knows by its header
/// may be a symbol an earlier piece has, which goes on in this one.
fn merge(file: &mut Parsed, piece: Parsed, offset: u32) {
    let mut places: Vec<usize> = Vec::with_capacity(piece.symbols.len());

    for mut symbol in piece.symbols {
        let is_known_by_header = offset > 0 && *symbol.lines.start() == 1;

        symbol.lines = symbol.lines.start() + offset..=symbol.lines.end() + offset;
        symbol.parent = symbol.parent.map(|parent| places[parent]);
        symbol.container = symbol.container.map(|container| Container {
            header: container.header.start() + offset..=container.header.end() + offset,
            closing: container.closing + offset,
            ..container
        });

        let earlier = file
            .symbols
            .iter()
            .rposition(|earlier| earlier.kind == symbol.kind && earlier.name == symbol.name)
            .filter(|_| is_known_by_header);

        places.push(earlier.unwrap_or(file.symbols.len()));

        let Some(earlier) = earlier.map(|index| &mut file.symbols[index]) else {
            file.symbols.push(symbol);
            continue;
        };

        earlier.lines = *earlier.lines.start()..=*symbol.lines.end();
        earlier.references.extend(symbol.references);

        if let (Some(container), Some(last)) = (&mut earlier.container, symbol.container) {
            container.closing = last.closing;
        }
    }

    let new: Vec<Import> = piece
        .imports
        .into_iter()
        .filter(|import| !file.imports.contains(import))
        .collect();

    file.imports.extend(new);
    file.namespace = file.namespace.take().or(piece.namespace);
}

/// A bracket left open, or the group of them a line leaves open.
#[derive(Clone, Debug)]
struct Scope {
    /// How far to the right the line that opens it starts.
    indent: usize,
    /// The declaration it belongs to.
    declaration: String,
    /// What closes it, from the outside in.
    closers: Vec<char>,
    /// The line that opens it; the first one, where nothing opens, for what is only known by a hunk's header.
    line: usize,
}

/// What a declaration is, once completed to be parsed on its own.
struct Probe {
    /// The declaration up to the bracket that opens its body.
    text: String,
    closers: Vec<char>,
    is_container: bool,
}

/// A run of known lines, with what they need around them to be parsed on their own.
#[derive(Default)]
struct Piece {
    /// What goes in the line before them: the declarations they sit in.
    opening: String,
    /// What closes a comment the lines start in.
    comment: &'static str,
    /// The brackets that close something nobody knows in the function the lines start in, in the order they come.
    orphans: Vec<char>,
    lines: Vec<String>,
    /// What goes after them.
    closing: String,
    /// The functions the lines start and end in the middle of.
    bodies: Vec<Body>,
    is_first: bool,
}

/// The lines of a function's body, by their place in the piece.
#[derive(Clone)]
struct Body {
    lines: Range<usize>,
    /// What closes the function, and what is around it when the lines end in it.
    closing: String,
}

impl Piece {
    /// Whether some symbol of the piece has the whole body.
    fn shows(&self, body: &Body, parsed: &Parsed) -> bool {
        // The line with what is missing comes before the piece's own...
        let before = u32::from(!self.is_first);
        let (first, last) = (body.lines.start as u32 + 1 + before, body.lines.end as u32 + before);

        parsed
            .symbols
            .iter()
            .any(|symbol| symbol.lines.contains(&first) && symbol.lines.contains(&last))
    }

    /// The text to parse, without the `hidden` bodies.
    fn text(&self, hidden: &[Body]) -> String {
        let mut lines = self.lines.clone();
        let mut opening = self.opening.clone();
        let mut closing = self.closing.clone();
        let is_hidden =
            |body: Option<&Body>| body.is_some_and(|body| hidden.iter().any(|other| other.lines == body.lines));

        if !is_hidden(self.bodies.first().filter(|body| body.lines.start == 0)) {
            for closer in self.orphans.iter().rev() {
                opening.push_str(match closer {
                    // The one block that may come before an `else`, in every language...
                    '}' => " if (true) {",
                    ')' => " (",
                    _ => " [",
                });
            }

            opening.push_str(self.comment);
        }

        for body in hidden {
            for line in &mut lines[body.lines.clone()] {
                line.clear();
            }

            if body.lines.end == lines.len() {
                closing.clone_from(&body.closing);
            } else {
                lines[body.lines.end - 1].clone_from(&body.closing);
            }
        }

        if !self.is_first {
            lines.insert(0, opening);
        }

        lines.push(closing);

        lines.join("\n")
    }
}

struct Repair<'a> {
    language: &'a dyn Language,
    path: &'a str,
    known: &'a KnownLines,
    /// How far each level of the code goes to the right.
    unit: usize,
    /// What the last piece left open.
    open: Vec<Scope>,
}

impl<'a> Repair<'a> {
    fn new(language: &'a dyn Language, path: &'a str, known: &'a KnownLines) -> Self {
        Self {
            language,
            path,
            known,
            unit: unit(known),
            open: Vec::new(),
        }
    }

    fn line(&self, index: usize) -> &'a str {
        self.known.lines[index].as_deref().unwrap_or_default()
    }

    /// Finds what is missing around a run of known lines. They go in order, as one may go on with what another opened.
    fn piece(&mut self, lines: Range<usize>) -> Piece {
        let mut scanner = Scanner::new(self.language.name());
        let mut piece = Piece {
            lines: lines.clone().map(|index| self.line(index).to_owned()).collect(),
            is_first: lines.start == 0,
            ..Piece::default()
        };

        // A comment that opened before goes on until it closes...
        let mut code = lines.start;

        if lines.start > 0 && self.line(lines.start).trim_start().starts_with('*') {
            piece.comment = " /*";
            scanner.in_comment = true;

            while code < lines.end && scanner.in_comment {
                scanner.brackets(self.line(code));
                code += 1;
            }
        }

        let mut outer = Vec::new();

        if let Some(first) = (code..lines.end).find(|&index| is_code(self.line(index))) {
            for (text, scope) in self.enclosing(lines.clone(), first) {
                piece.opening.push(' ');
                piece.opening.push_str(&text);
                outer.extend(scope);
            }
        }

        let is_in_function = outer.last().is_some_and(|scope| !self.is_container(scope));
        let around = closing(&outer[..outer.len().saturating_sub(1)]);
        let start = lines.start;
        let function_end = self.walk(code..lines.end, start, outer, &mut scanner, &mut piece);

        if is_in_function {
            piece.bodies.push(match function_end {
                Some(end) => Body {
                    lines: 0..end - start,
                    closing: "}".to_owned(),
                },
                None => Body {
                    lines: 0..lines.end - start,
                    closing: format!("}} {around}"),
                },
            });
        }

        // The function the lines end in, when they declare it...
        if let Some(index) = self.open.iter().position(|scope| !self.is_container(scope))
            && let scope = &self.open[index]
            && scope.line >= start
            && scope.line > 0
            && scope.closers.contains(&'}')
            && scope.line + 1 < lines.end
        {
            piece.bodies.push(Body {
                lines: scope.line + 1 - start..lines.end - start,
                closing: closing(&self.open[..=index]),
            });
        }

        piece.closing = self.ending();

        if scanner.in_comment {
            piece.closing.insert_str(0, "*/ ");
        }

        piece
    }

    /// What closes the scopes left open. A declaration whose parameters are cut gets a body too, or it would declare nothing.
    fn ending(&self) -> String {
        self.open
            .iter()
            .rev()
            .map(|scope| {
                let mut text = closing(std::slice::from_ref(scope));

                if scope.closers == [')'] && self.probe(&scope.declaration, scope.indent > 0).is_some() {
                    text.push_str("{} ");
                }

                text
            })
            .collect()
    }

    /// The scopes the lines start in, as far as the heading and the piece before tell, each with the text that opens it. One
    /// without a scope is opened by the lines themselves.
    fn enclosing(&mut self, lines: Range<usize>, first: usize) -> Vec<(String, Option<Scope>)> {
        let open = std::mem::take(&mut self.open);

        if lines.start == 0 {
            return Vec::new();
        }

        // Without a heading, nobody knows about a function, and a type is likely to go on, except in Rust, where a file has
        // many `impl` blocks...
        let outermost = || {
            open.first()
                .filter(|scope| self.language.name() != "rust" && scope.indent == 0 && self.is_container(scope))
                .map(|scope| (0, scope.declaration.clone()))
        };
        let mut declarations: Vec<(usize, String)> = Vec::new();

        match self.heading(lines.start) {
            None => declarations.extend(outermost()),
            Some(heading) => {
                if let Some(index) = open.iter().rposition(|scope| scope.declaration.starts_with(heading)) {
                    let kept = open[..=index].iter();
                    declarations.extend(kept.map(|scope| (scope.indent, scope.declaration.clone())));
                } else if self.is_member(heading, lines.start) {
                    declarations.push(outermost().unwrap_or((0, UNKNOWN_TYPE.to_owned())));
                    declarations.push((self.unit, heading.to_owned()));
                } else {
                    declarations.push((0, heading.to_owned()));
                }
            }
        }

        let line = self.line(first);
        let (first_indent, closes) = (indent(line), starts_with_closer(line));
        let opens_body = line.trim_start().starts_with('{');
        let mut scopes = Vec::new();

        for (depth, declaration) in declarations {
            // What the first line is not inside of ended before it...
            if first_indent < depth || (first_indent == depth && !closes && !opens_body) {
                break;
            }

            let scope = |closers| Scope {
                indent: depth,
                declaration: declaration.clone(),
                closers,
                line: 0,
            };

            if first_indent == depth && opens_body {
                scopes.push((declaration, None));
                break;
            }

            if declaration == UNKNOWN_TYPE {
                scopes.push((self.unknown_type(), Some(scope(vec!['}']))));
                continue;
            }

            let left_open = left_open(&declaration, self.language.name());

            // The declaration may go on in the known lines, which close its parameters...
            let probe = self
                .probe(&declaration, depth > 0)
                .filter(|_| left_open.first() != Some(&')') || !self.is_declaring(lines.clone(), depth));

            match probe {
                Some(probe) => scopes.push((probe.text, Some(scope(probe.closers)))),
                None if !left_open.is_empty() => {
                    let scope = scope(left_open);
                    scopes.push((declaration, Some(scope)));
                }
                None => break,
            }
        }

        // The unknown type is only there for its method...
        if let [(text, _)] = scopes.as_slice()
            && *text == self.unknown_type()
        {
            scopes.clear();
        }

        scopes
    }

    fn heading(&self, start: usize) -> Option<&'a str> {
        let (_, heading) = self.known.headings.iter().find(|(index, _)| *index == start)?;

        (start > 0).then_some(heading.as_str())
    }

    /// Whether the lines start in the parameters of a declaration, whose end comes at its indent, with its body.
    fn is_declaring(&self, mut lines: Range<usize>, depth: usize) -> bool {
        let end = lines
            .find(|&index| is_code(self.line(index)) && indent(self.line(index)) <= depth)
            .map(|index| self.line(index));

        end.is_some_and(|line| {
            let opens = !left_open(line, self.language.name()).is_empty();

            line.trim_start().starts_with(')') || (starts_with_closer(line) && opens)
        })
    }

    fn unknown_type(&self) -> String {
        match self.language.name() {
            "rust" => format!("impl {UNKNOWN_TYPE} {{"),
            _ => format!("class {UNKNOWN_TYPE} {{"),
        }
    }

    /// Whether the heading declares something inside a type, which git tells when it knows the language.
    fn is_member(&self, heading: &str, start: usize) -> bool {
        let shown = self.known.lines[..start]
            .iter()
            .rev()
            .flatten()
            .find(|line| line.trim_start().starts_with(heading));

        if let Some(shown) = shown {
            return indent(shown) > 0;
        }

        let first_word = heading.split_whitespace().next().unwrap_or_default();

        match self.language.name() {
            "rust" => {
                (heading.contains(" fn ") || heading.starts_with("fn "))
                    && ["(self", "(mut self", "(&self", "(&mut self", "Self"]
                        .iter()
                        .any(|part| heading.contains(part))
            }
            "php" => {
                heading.contains("function ")
                    && ["public", "protected", "private", "static", "abstract", "final"].contains(&first_word)
            }
            _ => self.probe(heading, false).is_none() && self.probe(heading, true).is_some(),
        }
    }

    fn is_container(&self, scope: &Scope) -> bool {
        scope.declaration == UNKNOWN_TYPE
            || self
                .probe(&scope.declaration, scope.indent > 0)
                .is_some_and(|probe| probe.is_container)
    }

    /// Completes a declaration, which git may have cut short, or none when it doesn't declare a symbol with a body.
    fn probe(&self, declaration: &str, is_member: bool) -> Option<Probe> {
        let name = self.language.name();
        let declaration = declaration.trim();
        let open = left_open(declaration, name);

        if open.is_empty() && declaration.ends_with([';', '}', ',']) {
            return None;
        }

        let complete = |text: &str| {
            let end: String = left_open(text, name).iter().rev().collect();

            (format!("{text}{end} {{"), vec!['}'])
        };
        let as_is = open.contains(&'}').then(|| (declaration.to_owned(), open));
        let up_to = |bracket| declaration.rfind(bracket).map(|end| complete(&declaration[..=end]));
        let without_parameters = declaration.find('(').map(|start| complete(&declaration[..=start]));
        let mut candidates: Vec<(String, Vec<char>)> =
            [as_is, Some(complete(declaration))].into_iter().flatten().collect();
        let shorter = [without_parameters, up_to(')')].into_iter().flatten();

        // One that was cut parses better without its last piece...
        if declaration.len() + 4 > HEADING_LENGTH {
            candidates.splice(0..0, shorter);
        } else {
            candidates.extend(shorter);
        }

        candidates.into_iter().find_map(|(text, closers)| {
            let tag = if name == "php" { "<?php " } else { "" };
            let end: String = closers.iter().rev().collect();
            let source = if is_member {
                format!("{tag}{} {text} {end} }}", self.unknown_type())
            } else {
                format!("{tag}{text} {end}")
            };
            let parsed = self.language.parse(self.path, &source);
            let symbol = parsed.symbols.get(usize::from(is_member))?;

            Some(Probe {
                is_container: symbol.container.is_some(),
                text,
                closers,
            })
        })
    }

    /// Follows the brackets of the lines, taking out of the piece the code that sits in something unknown, and leaves in
    /// `self.open` what is still open at the end. Returns where the function the lines start in ends, if it does.
    fn walk(
        &mut self,
        lines: Range<usize>,
        start: usize,
        mut outer: Vec<Scope>,
        scanner: &mut Scanner,
        piece: &mut Piece,
    ) -> Option<usize> {
        let outside = outer.len().saturating_sub(1);
        let mut function_end = None;
        let mut local: Vec<Scope> = Vec::new();
        // The depth of what an unknown member of a type, or an unknown function, may sit at...
        let limit = |repair: &Self, outer: &[Scope]| match outer.last() {
            None => Some(0),
            Some(scope) if repair.is_container(scope) => Some(scope.indent + repair.unit),
            Some(_) => None,
        };
        let mut depth = limit(self, &outer);
        let first = lines.clone().find(|&index| is_code(self.line(index)));
        let mut is_hidden =
            start > 0 && first.is_some_and(|first| depth.is_some_and(|depth| indent(self.line(first)) > depth));

        for index in lines {
            let line = self.line(index);

            if line.trim().is_empty() {
                continue;
            }

            let is_code = is_code(line) && !scanner.in_comment;
            let brackets = scanner.brackets(line);

            if !is_code {
                if is_hidden {
                    piece.lines[index - start].clear();
                }

                continue;
            }

            let (indent, closes) = (indent(line), starts_with_closer(line));

            // Code never goes to the left of what it is inside of, whatever the brackets seem to say...
            local.retain(|scope| scope.indent <= indent);

            if local.is_empty() {
                if is_hidden && depth.is_none_or(|depth| indent < depth || (indent == depth && !closes)) {
                    is_hidden = false;
                }

                if !is_hidden {
                    while let Some(ended) =
                        outer.pop_if(|scope| scope.indent > indent || (scope.indent == indent && !closes))
                    {
                        piece.lines[index - start].insert_str(0, &closing(&[ended]));
                        depth = limit(self, &outer);
                    }

                    is_hidden = closes && depth.is_some_and(|depth| indent >= depth);
                }
            }

            if is_hidden {
                piece.lines[index - start].clear();
            }

            for bracket in brackets {
                if let Some(closer) = closer_of(bracket) {
                    local.push(Scope {
                        indent,
                        declaration: String::new(),
                        closers: vec![closer],
                        line: index,
                    });

                    continue;
                }

                if let Some(opener) = local.iter().rposition(|scope| scope.closers == [bracket]) {
                    local.truncate(opener);
                    continue;
                }

                if is_hidden || !local.is_empty() {
                    continue;
                }

                match outer.last_mut() {
                    Some(scope) if indent <= scope.indent => {
                        scope.closers.pop();

                        if scope.closers.is_empty() {
                            outer.pop();

                            if outer.len() == outside {
                                function_end.get_or_insert(index + 1);
                            }

                            depth = limit(self, &outer);
                        }
                    }
                    Some(_) if depth.is_none() => piece.orphans.push(bracket),
                    _ => {}
                }
            }

            if is_hidden && local.is_empty() && depth.is_some_and(|depth| indent <= depth) {
                is_hidden = false;
            }
        }

        // The code that opened these is not in the text...
        if is_hidden {
            local.clear();
        }

        self.open = outer;

        for scope in local {
            match self.open.last_mut() {
                Some(last) if last.line == scope.line => {
                    last.closers.extend(scope.closers);
                }
                _ => {
                    let declaration = self.declaration_at(scope.line, scope.indent);
                    self.open.push(Scope { declaration, ..scope });
                }
            }
        }

        function_end
    }

    /// The declaration a bracket opened at the line belongs to: the line itself, or the one its parameters started on, or
    /// the one above when the bracket has a line of its own.
    fn declaration_at(&self, line: usize, depth: usize) -> String {
        let is_declaration = |text: &str| {
            indent(text) == depth
                && text
                    .trim_start()
                    .starts_with(|first: char| first.is_alphabetic() || first == '_' || first == '$')
        };

        self.known.lines[..=line]
            .iter()
            .rev()
            .map_while(Option::as_deref)
            .find(|text| is_declaration(text))
            .unwrap_or_default()
            .trim()
            .to_owned()
    }
}

/// The runs of known lines.
fn stretches(known: &KnownLines) -> Vec<Range<usize>> {
    let mut stretches: Vec<Range<usize>> = Vec::new();

    for (index, _) in known.lines.iter().enumerate().filter(|(_, line)| line.is_some()) {
        match stretches.last_mut() {
            Some(last) if last.end == index => last.end += 1,
            _ => stretches.push(index..index + 1),
        }
    }

    stretches
}

/// What closes the scopes, from the inside out.
fn closing(scopes: &[Scope]) -> String {
    let mut text: String = scopes
        .iter()
        .rev()
        .flat_map(|scope| scope.closers.iter().rev())
        .collect();

    if !text.is_empty() {
        text.push(' ');
    }

    text
}

fn indent(line: &str) -> usize {
    line.chars()
        .take_while(|char| char.is_whitespace())
        .map(|char| if char == '\t' { TAB } else { 1 })
        .sum()
}

/// The smallest step between the indents of the known lines, up to four spaces.
fn unit(known: &KnownLines) -> usize {
    let mut previous = 0;
    let mut unit = TAB;

    for line in known.lines.iter().flatten().filter(|line| is_code(line)) {
        let indent = indent(line);
        let step = indent.abs_diff(previous);

        if step >= 2 {
            unit = unit.min(step);
        }

        previous = indent;
    }

    unit
}

fn starts_with_closer(line: &str) -> bool {
    line.trim_start().starts_with(['}', ')', ']'])
}

/// Whether the line has something other than a comment.
fn is_code(line: &str) -> bool {
    let line = line.trim_start();

    !line.is_empty()
        && !["//", "/*", "*", "<!--"].iter().any(|start| line.starts_with(start))
        && (!line.starts_with('#') || line.starts_with("#[") || line.starts_with("#!["))
}

fn closer_of(bracket: char) -> Option<char> {
    match bracket {
        '{' => Some('}'),
        '(' => Some(')'),
        '[' => Some(']'),
        _ => None,
    }
}

/// What would close the brackets the text leaves open, from the outside in.
fn left_open(text: &str, language: &str) -> Vec<char> {
    let mut open: Vec<char> = Vec::new();

    for bracket in Scanner::new(language).brackets(text) {
        match closer_of(bracket) {
            Some(closer) => open.push(closer),
            None => {
                if let Some(opener) = open.iter().rposition(|closer| *closer == bracket) {
                    open.truncate(opener);
                }
            }
        }
    }

    open
}

/// Finds the brackets of the code line by line, leaving out the ones in strings and comments. A string is taken to end
/// with its line: one that goes on rarely has a bracket without its pair.
struct Scanner {
    is_rust: bool,
    is_php: bool,
    in_comment: bool,
}

impl Scanner {
    fn new(language: &str) -> Self {
        Self {
            is_rust: language == "rust",
            is_php: language == "php",
            in_comment: false,
        }
    }

    fn brackets(&mut self, line: &str) -> Vec<char> {
        let mut found = Vec::new();
        let chars: Vec<char> = line.chars().collect();
        let mut index = 0;

        while let Some(&char) = chars.get(index) {
            let next = chars.get(index + 1).copied();
            index += 1;

            if self.in_comment {
                if (char, next) == ('*', Some('/')) {
                    self.in_comment = false;
                    index += 1;
                }

                continue;
            }

            match char {
                '/' if next == Some('/') => break,
                '/' if next == Some('*') => {
                    self.in_comment = true;
                    index += 1;
                }
                '#' if self.is_php && next != Some('[') => break,
                // A lifetime, as opposed to a character...
                '\'' if self.is_rust && next != Some('\\') && chars.get(index + 1) != Some(&'\'') => {}
                '"' | '\'' | '`' => {
                    while let Some(&inside) = chars.get(index) {
                        index += 1;

                        if inside == '\\' {
                            index += 1;
                        } else if inside == char {
                            break;
                        }
                    }
                }
                '{' | '}' | '(' | ')' | '[' | ']' => found.push(char),
                _ => {}
            }
        }

        found
    }
}

/// Takes out the type that stood for the unknown one, leaving its methods on their own.
fn without_unknown_types(parsed: Parsed) -> Parsed {
    let is_unknown = |symbol: &Symbol| symbol.path.last().is_some_and(|name| name == UNKNOWN_TYPE);

    if !parsed.symbols.iter().any(is_unknown) {
        return parsed;
    }

    // Where each symbol goes, once the ones taken out leave their places...
    let mut places: Vec<Option<usize>> = Vec::with_capacity(parsed.symbols.len());
    let mut kept = 0;

    for symbol in &parsed.symbols {
        places.push((!is_unknown(symbol)).then_some(kept));
        kept += usize::from(!is_unknown(symbol));
    }

    let symbols = parsed
        .symbols
        .into_iter()
        .filter(|symbol| !is_unknown(symbol))
        .map(|mut symbol| {
            for separator in ["::", "."] {
                symbol.name = symbol.name.replace(&format!("{UNKNOWN_TYPE}{separator}"), "");
            }

            symbol.path.retain(|name| name != UNKNOWN_TYPE);
            symbol.parent = symbol.parent.and_then(|parent| places[parent]);
            symbol.references = symbol.references.into_iter().filter_map(without_unknown_type).collect();

            symbol
        })
        .collect();

    Parsed { symbols, ..parsed }
}

fn without_unknown_type(reference: Reference) -> Option<Reference> {
    match reference {
        Reference::Name(name) if name == UNKNOWN_TYPE => None,
        // What it calls on its own type is only known by its name...
        Reference::Path(mut path) if path.iter().any(|name| name == UNKNOWN_TYPE) => {
            path.retain(|name| name != UNKNOWN_TYPE);

            path.pop().map(|name| Reference::Method { name, on_self: false })
        }
        Reference::Method { name, on_self: true } => Some(Reference::Method { name, on_self: false }),
        reference => Some(reference),
    }
}

/// A Vue component from its pieces: the script goes through the same repair as any other code, and each block gets the
/// tags that are missing. A stretch only belongs to a block when it shows one of the block's tags, as nothing else tells a
/// script from a style.
fn component(path: &str, known: &KnownLines) -> String {
    let mut script = KnownLines {
        lines: vec![None; known.lines.len()],
        headings: Vec::new(),
        is_whole: false,
    };
    let mut text = vec![String::new(); known.lines.len() + 1];
    let mut before = vec![String::new(); known.lines.len() + 1];

    for stretch in stretches(known) {
        let line = |index: usize| known.lines[index].as_deref().unwrap_or_default();
        let mut block = stretch.clone().find_map(|index| tag(line(index))).and_then(|tag| {
            let Tag::Close(name) = tag else { return None };

            Some(name)
        });

        if let Some(name) = block.filter(|_| stretch.start > 0) {
            text[stretch.start - 1].push_str(if name == "script" {
                "<script setup lang=\"ts\">"
            } else {
                "<template>"
            });

            if name == "script" {
                let heading = known.headings.iter().find(|(index, _)| *index == stretch.start);
                script.headings.extend(heading.cloned());
            }
        }

        for index in stretch.clone() {
            match tag(line(index)) {
                Some(found) => {
                    text[index] = line(index).to_owned();
                    block = match found {
                        Tag::Open(name) => Some(name),
                        Tag::Close(_) => None,
                    };
                }
                None if block == Some("script") => script.lines[index] = Some(line(index).to_owned()),
                None if block.is_some() => text[index] = line(index).to_owned(),
                None => {}
            }
        }

        if let Some(name) = block {
            before[stretch.end].push_str(&format!("</{name}>"));
        }
    }

    let mut repair = Repair::new(&TYPESCRIPT, path, &script);

    // What opens a piece of the script goes after its tag, and what closes it, before...
    for stretch in stretches(&script) {
        let piece = repair.piece(stretch.clone());
        let lines = piece.text(&[]);
        let mut lines = lines.split('\n');

        if stretch.start > 0 {
            text[stretch.start - 1].push_str(lines.next().unwrap_or_default());
        }

        for (index, line) in stretch.clone().zip(lines) {
            line.clone_into(&mut text[index]);
        }

        before[stretch.end].insert_str(0, &piece.closing);
    }

    before
        .iter()
        .zip(&text)
        .map(|(before, text)| format!("{before}{text}\n"))
        .collect()
}

enum Tag {
    Open(&'static str),
    Close(&'static str),
}

/// The tag of a block of a component, which starts its line.
fn tag(line: &str) -> Option<Tag> {
    let named = |rest: &str| {
        ["script", "template", "style"].into_iter().find(|name| {
            rest.strip_prefix(name)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(['>', ' ']))
        })
    };

    if let Some(rest) = line.strip_prefix("</") {
        return named(rest).map(Tag::Close);
    }

    named(line.strip_prefix('<')?).map(Tag::Open)
}
