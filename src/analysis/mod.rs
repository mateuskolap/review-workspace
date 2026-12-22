//! Static analysis of a round's diff: which symbols changed, and the steps of the review script they become.

mod fragments;
mod generated;
mod language;
mod links;
mod moves;
mod order;
mod php;
mod resolve;
mod rust;
mod syntax;
mod typescript;
mod vue;

use std::collections::HashMap;

use crate::git::CommitFiles;
use crate::git::diff::{self, FileDiff, FileStatus, Hunk, LineKind};
use crate::git::patch::{ChangedFile, KnownLines};
use crate::models::{ChangeType, StepKind, SymbolKind};
use generated::Generated;
use language::for_path;
pub use language::{Container, Import, Language, Parsed, Reference, Symbol};
use resolve::Node;

/// A step the analysis found, before it is saved. The script's order is the order of the steps returned.
#[derive(Clone, Debug, PartialEq)]
pub struct StepDraft {
    pub kind: StepKind,
    pub language: Option<&'static str>,
    pub file_path: String,
    pub symbol_name: Option<String>,
    pub symbol_kind: Option<SymbolKind>,
    pub change_type: ChangeType,
    /// Only the hunks of this step, in unified diff format.
    pub diff: String,
    pub lines_changed: u32,
    /// The steps before this one that it uses, as positions in the script.
    pub depends_on: Vec<usize>,
    /// For a test, the step of the symbol it tests, as a position in the script.
    pub tests: Option<usize>,
    /// For a symbol that moved, the file it was in, when it was another one.
    pub previous_file_path: Option<String>,
    /// For a symbol that moved, the name it had, when it was another one.
    pub previous_symbol_name: Option<String>,
    /// The symbols whose code uses this step's symbols, changed or not, as they are after the change.
    pub callers: Vec<Link>,
    /// The symbols this step's symbols use, changed or not.
    pub callees: Vec<Link>,
}

/// A symbol on the other end of a use, for the reviewer to find it: who calls a step, or whom a step calls.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub file_path: String,
    pub symbol_name: String,
    pub symbol_kind: SymbolKind,
    /// The 1-based line the symbol starts on, after the change, or before it for a symbol that was removed.
    pub line: u32,
    /// The step of the symbol, as a position in the script, when it changed.
    pub step: Option<usize>,
}

/// A step before the script is ordered, with the symbol it stands for, if any.
struct Candidate {
    draft: StepDraft,
    symbol: Option<ChangedSymbol>,
}

impl From<StepDraft> for Candidate {
    fn from(draft: StepDraft) -> Self {
        Self { draft, symbol: None }
    }
}

/// A changed symbol: how the dependency graph sees it, and its code before and after the change.
#[derive(Clone)]
struct ChangedSymbol {
    /// How the symbol is shown (`Cart::total`).
    name: String,
    node: Node,
    /// Its code before the change, unless it is new.
    before: Option<Code>,
    /// Its code after the change, unless it was removed.
    after: Option<Code>,
}

/// A symbol's code in one version of its file.
#[derive(Clone, Debug, PartialEq)]
struct Code {
    /// The 1-based line the symbol starts on.
    first_line: u32,
    lines: Vec<String>,
}

/// Where the analysis reads the two versions of a file, as they are in the snapshot's commits.
pub trait Sources {
    /// The file before the change, when it existed and is text.
    fn before(&self, path: &str) -> Option<String>;

    /// The file after the change, when it exists and is text.
    fn after(&self, path: &str) -> Option<String>;

    /// The path of every file after the change, to look beyond the changed symbols. Without them, the callers and
    /// callees of a step are found among the changed symbols alone.
    fn head_files(&self) -> Vec<String> {
        Vec::new()
    }
}

impl Sources for CommitFiles {
    fn before(&self, path: &str) -> Option<String> {
        self.at_base(path)
    }

    fn after(&self, path: &str) -> Option<String> {
        self.at_head(path)
    }

    fn head_files(&self) -> Vec<String> {
        self.paths_at_head()
    }
}

/// The files of a patch, which are only whole when the patch creates them.
struct PatchedFiles<'a>(&'a [ChangedFile]);

impl PatchedFiles<'_> {
    fn whole(&self, side: usize, is_file: impl Fn(&FileDiff) -> bool) -> Option<String> {
        let file = self.0.iter().find(|file| is_file(&file.diff))?;

        file.versions.as_ref()?[side].text()
    }
}

impl Sources for PatchedFiles<'_> {
    fn before(&self, path: &str) -> Option<String> {
        self.whole(0, |file| file.before_path() == path && file.status != FileStatus::Added)
    }

    fn after(&self, path: &str) -> Option<String> {
        self.whole(1, |file| file.path == path && file.status != FileStatus::Deleted)
    }
}

/// Turns a unified diff into the review script: one step per changed symbol, one per block of changes outside
/// symbols, and one per generated file. What is used comes before what uses it, symbols that use each other share
/// a step, and tests come right after the symbol they test. Where nothing decides, the order is the file's.
pub fn analyze(diff: &str, sources: &dyn Sources) -> Vec<StepDraft> {
    let files = diff::parse(diff);

    script(&files, sources, |file| outlines(&files[file], sources))
}

/// Turns a change that comes as a patch into its review script, as [`analyze`] does, from the patch alone. The symbols
/// come from the lines it shows and from the headers of its hunks, and only use one another.
pub fn analyze_patch(files: &[ChangedFile]) -> Vec<StepDraft> {
    let diffs: Vec<FileDiff> = files.iter().map(|file| file.diff.clone()).collect();

    script(&diffs, &PatchedFiles(files), |file| partial_outlines(&files[file]))
}

/// The script of the files, with `outlines` giving the two versions of each one, by its index.
fn script(
    files: &[FileDiff],
    sources: &dyn Sources,
    outlines: impl Fn(usize) -> Option<[Outline; 2]>,
) -> Vec<StepDraft> {
    let generated = Generated::new(sources);

    let candidates = files
        .iter()
        .enumerate()
        .flat_map(|(index, file)| {
            if generated.contains(&file.path) {
                vec![generated_step(file).into()]
            } else {
                file_steps(file, outlines(index))
            }
        })
        .collect();

    let arranged = order::arrange(moves::pair(candidates));

    links::attach(arranged, sources, &generated)
}

/// The two versions of the file, or none when its language isn't covered or it can't be read.
fn outlines(file: &FileDiff, sources: &dyn Sources) -> Option<[Outline; 2]> {
    let language = for_path(&file.path).filter(|_| !file.binary)?;
    let before = match file.status {
        FileStatus::Added => String::new(),
        _ => sources.before(file.before_path())?,
    };
    let after = match file.status {
        FileStatus::Deleted => String::new(),
        _ => sources.after(&file.path)?,
    };

    Some([
        Outline::new(language, file.before_path(), &before),
        Outline::new(language, &file.path, &after),
    ])
}

fn partial_outlines(file: &ChangedFile) -> Option<[Outline; 2]> {
    let language = for_path(&file.diff.path)?;
    let [before, after] = file.versions.as_ref()?;

    Some([
        Outline::partial(language, file.diff.before_path(), before),
        Outline::partial(language, &file.diff.path, after),
    ])
}

impl StepDraft {
    /// A step that stands for no symbol: a block of lines or a generated file.
    fn without_symbol(
        kind: StepKind,
        language: Option<&'static str>,
        file: &FileDiff,
        diff: String,
        lines_changed: u32,
    ) -> Self {
        Self {
            kind,
            language,
            file_path: file.path.clone(),
            symbol_name: None,
            symbol_kind: None,
            change_type: file_change(file),
            diff,
            lines_changed,
            depends_on: Vec::new(),
            tests: None,
            previous_file_path: None,
            previous_symbol_name: None,
            callers: Vec::new(),
            callees: Vec::new(),
        }
    }
}

fn generated_step(file: &FileDiff) -> StepDraft {
    let diff = if file.hunks.is_empty() {
        file.header.clone()
    } else {
        file.hunks.iter().map(render_whole).collect()
    };

    StepDraft::without_symbol(
        StepKind::Generated,
        None,
        file,
        diff,
        file.additions() + file.deletions(),
    )
}

/// What happened to a whole file, for the steps that stand for it rather than for a symbol in it.
fn file_change(file: &FileDiff) -> ChangeType {
    match file.status {
        FileStatus::Added => ChangeType::Added,
        FileStatus::Deleted => ChangeType::Deleted,
        FileStatus::Renamed if file.hunks.is_empty() => ChangeType::Renamed,
        FileStatus::Renamed | FileStatus::Modified => ChangeType::Modified,
    }
}

fn file_steps(file: &FileDiff, outlines: Option<[Outline; 2]>) -> Vec<Candidate> {
    let language = for_path(&file.path).filter(|_| !file.binary);
    let (Some(language), Some([before, after])) = (language, outlines) else {
        return hunk_steps(file, language.map(Language::name));
    };

    let mut groups = group_lines(file, &before, &after);
    let changed_owners: Vec<String> = groups
        .iter()
        .filter(|group| is_changed(&group.entries))
        .filter_map(|group| group.owner.clone())
        .collect();

    let mut steps: Vec<((usize, usize), Candidate)> = Vec::new();

    for group in groups.drain(..).filter(|group| is_changed(&group.entries)) {
        match &group.owner {
            None => {
                for run in group.runs().filter(|run| has_content(file, run)) {
                    steps.push((run[0].position(), block_step(file, run, language.name()).into()));
                }
            }
            Some(key) => {
                let step = symbol_step(file, &group, key, [&before, &after], &changed_owners, language);

                steps.extend(step.map(|step| (group.entries[0].position(), step)));
            }
        }
    }

    // Never let a file with changes vanish from the script, as when only blank lines changed...
    if steps.is_empty() {
        return hunk_steps(file, Some(language.name()));
    }

    steps.sort_by_key(|(position, _)| *position);

    steps.into_iter().map(|(_, step)| step).collect()
}

/// A block step per hunk, for files whose language the analysis doesn't cover, and the fallback when a file can't be read.
fn hunk_steps(file: &FileDiff, language: Option<&'static str>) -> Vec<Candidate> {
    if file.hunks.is_empty() {
        return vec![StepDraft::without_symbol(StepKind::Hunk, language, file, file.header.clone(), 0).into()];
    }

    file.hunks
        .iter()
        .map(|hunk| {
            let lines_changed = hunk.lines.iter().filter(|line| line.kind.is_change()).count() as u32;

            StepDraft::without_symbol(StepKind::Hunk, language, file, render_whole(hunk), lines_changed).into()
        })
        .collect()
}

fn block_step(file: &FileDiff, run: &[Entry], language: &'static str) -> StepDraft {
    StepDraft::without_symbol(StepKind::Hunk, Some(language), file, render(file, run), changed(run))
}

fn symbol_step(
    file: &FileDiff,
    group: &Group,
    key: &str,
    [before, after]: [&Outline; 2],
    changed_owners: &[String],
    language: &dyn Language,
) -> Option<Candidate> {
    let (old, new) = (before.find(key), after.find(key));
    let symbol = new.or(old)?;
    // What a symbol uses is read from the version that is shown: the old one for a symbol that was removed...
    let shown = if new.is_some() { after } else { before };
    let change_type = match (old, new) {
        (Some(_), Some(_)) => ChangeType::Modified,
        // Pieces of a file may show a declaration on one side alone when the change is only in its body...
        _ if shown.is_partial && !is_declared(file, symbol, new.is_some()) => ChangeType::Modified,
        (None, _) => ChangeType::Added,
        (_, None) => ChangeType::Deleted,
    };

    if symbol.container.is_some() {
        let wholly = old.is_none() || new.is_none();
        let framing_only = group
            .entries
            .iter()
            .filter(|entry| entry.kind.is_change())
            .all(|entry| is_framing(file, entry, old, new, wholly));
        let has_nested_change = changed_owners
            .iter()
            .any(|other| other != key && (before.is_inside(other, key) || after.is_inside(other, key)));

        // A new or removed `impl` is just the wrapper of its methods, which have steps of their own...
        // ...but a class keeps one, as its header says what it extends.
        let stands_alone = symbol
            .container
            .as_ref()
            .is_some_and(|container| container.stands_alone);

        if framing_only && (!wholly || (has_nested_change && !stands_alone)) {
            return None;
        }
    }

    // One hunk for each hunk of the file the symbol's lines come from...
    let diff = group.hunks().map(|entries| render(file, entries)).collect();
    let lines_changed = changed(&group.entries);

    let (old_code, new_code) = (old.map(|old| before.code(old)), new.map(|new| after.code(new)));

    // A symbol whose code is the same, line for line, only changed places in its file...
    let (kind, change_type) = match (&old_code, &new_code) {
        (Some(old), Some(new)) if old.lines == new.lines => (StepKind::Moved, ChangeType::Moved),
        _ => (StepKind::Symbol, change_type),
    };

    let draft = StepDraft {
        kind,
        language: Some(language.name()),
        file_path: file.path.clone(),
        symbol_name: Some(symbol.name.clone()),
        symbol_kind: Some(symbol.kind),
        change_type,
        diff,
        lines_changed,
        depends_on: Vec::new(),
        tests: None,
        previous_file_path: None,
        previous_symbol_name: None,
        callers: Vec::new(),
        callees: Vec::new(),
    };
    let node = Node {
        file: file.path.clone(),
        family: language.family(),
        module: shown
            .namespace
            .clone()
            .unwrap_or_else(|| language.module_path(&file.path)),
        path: symbol.path.clone(),
        kind: symbol.kind,
        is_test: symbol.is_test || language.is_test_file(&file.path),
        references: symbol.references.clone(),
        imports: shown.imports.clone(),
    };

    Some(Candidate {
        draft,
        symbol: Some(ChangedSymbol {
            name: symbol.name.clone(),
            node,
            before: old_code,
            after: new_code,
        }),
    })
}

/// Whether the change brings, or takes away, the line that names the symbol.
fn is_declared(file: &FileDiff, symbol: &Symbol, is_new: bool) -> bool {
    let Some(name) = symbol.path.last() else { return false };
    let kind = if is_new { LineKind::Added } else { LineKind::Removed };

    file.hunks.iter().flat_map(|hunk| &hunk.lines).any(|line| {
        let number = if is_new { line.new_number } else { line.old_number };

        line.kind == kind
            && number.is_some_and(|number| symbol.lines.contains(&number))
            && line.text.contains(name.as_str())
    })
}

/// Whether a changed line of a container says nothing about its contents: a blank line, its closing brace, or
/// its header when the whole container came or went.
fn is_framing(file: &FileDiff, entry: &Entry, old: Option<&Symbol>, new: Option<&Symbol>, wholly: bool) -> bool {
    if entry.text(file).trim().is_empty() {
        return true;
    }

    let (symbol, number) = match entry.kind {
        LineKind::Removed => (old, entry.old_number),
        _ => (new, entry.new_number),
    };
    let container = symbol.and_then(|symbol| symbol.container.as_ref());
    let (Some(container), Some(number)) = (container, number) else {
        return false;
    };

    number == container.closing || (wholly && container.header.contains(&number))
}

/// The symbols of one version of a file, and which symbol each line belongs to.
struct Outline {
    lines: Vec<String>,
    symbols: Vec<Symbol>,
    imports: Vec<Import>,
    namespace: Option<Vec<String>>,
    /// A name for each symbol that is the same in the old and the new version, even among symbols with the same name.
    keys: Vec<String>,
    /// For each line, counting from 0, the innermost symbol that contains it.
    owners: Vec<Option<usize>>,
    /// Whether only pieces of the file are known.
    is_partial: bool,
}

impl Outline {
    fn new(language: &dyn Language, path: &str, source: &str) -> Self {
        let lines = source.lines().map(str::to_owned).collect();

        Self::of(language.parse(path, source), lines)
    }

    /// The outline of what a patch shows of the file, with the lines it doesn't show left empty.
    fn partial(language: &dyn Language, path: &str, known: &KnownLines) -> Self {
        let lines = known
            .lines
            .iter()
            .map(|line| line.clone().unwrap_or_default())
            .collect();

        Self {
            is_partial: !known.is_whole,
            ..Self::of(fragments::parse(language, path, known), lines)
        }
    }

    fn of(parsed: Parsed, lines: Vec<String>) -> Self {
        let Parsed {
            symbols,
            imports,
            namespace,
        } = parsed;
        let mut seen: HashMap<String, usize> = HashMap::new();

        let keys = symbols
            .iter()
            .map(|symbol| {
                let key = format!("{:?} {}", symbol.kind, symbol.name);
                let count = seen.entry(key.clone()).or_default();
                *count += 1;

                if *count == 1 { key } else { format!("{key} #{count}") }
            })
            .collect();

        let mut owners = vec![None; lines.len()];

        // Outer symbols come first, so the inner ones paint over them...
        for (index, symbol) in symbols.iter().enumerate() {
            for line in symbol.lines.clone() {
                if let Some(owner) = owners.get_mut(line as usize - 1) {
                    *owner = Some(index);
                }
            }
        }

        Self {
            lines,
            symbols,
            imports,
            namespace,
            keys,
            owners,
            is_partial: false,
        }
    }

    fn code(&self, symbol: &Symbol) -> Code {
        let (first, last) = (*symbol.lines.start() as usize, *symbol.lines.end() as usize);

        Code {
            first_line: *symbol.lines.start(),
            lines: self
                .lines
                .get(first - 1..last.min(self.lines.len()))
                .unwrap_or_default()
                .to_vec(),
        }
    }

    fn owner(&self, line: Option<u32>) -> Option<String> {
        let index = (*self.owners.get(line? as usize - 1)?)?;

        Some(self.keys[index].clone())
    }

    fn find(&self, key: &str) -> Option<&Symbol> {
        self.keys
            .iter()
            .position(|candidate| candidate == key)
            .map(|index| &self.symbols[index])
    }

    /// Whether the symbol named `key` sits somewhere inside the one named `container`.
    fn is_inside(&self, key: &str, container: &str) -> bool {
        let mut current = self.keys.iter().position(|candidate| candidate == key);

        while let Some(parent) = current.and_then(|index| self.symbols[index].parent) {
            if self.keys[parent] == container {
                return true;
            }

            current = Some(parent);
        }

        false
    }
}

/// The lines of a file's diff that belong to one symbol, or to no symbol.
struct Group {
    owner: Option<String>,
    entries: Vec<Entry>,
}

/// A line of the diff as one group sees it. A context line whose two sides belong to different symbols (git
/// aligned the closing brace of one with that of another) is a removal for one group and an addition for the other.
#[derive(Clone, Copy)]
struct Entry {
    hunk: usize,
    line: usize,
    kind: LineKind,
    /// The line's number in the old file, for context and removed lines.
    old_number: Option<u32>,
    /// The line's number in the new file, for context and added lines.
    new_number: Option<u32>,
}

impl Entry {
    fn text<'a>(&self, file: &'a FileDiff) -> &'a str {
        &file.hunks[self.hunk].lines[self.line].text
    }

    fn position(&self) -> (usize, usize) {
        (self.hunk, self.line)
    }
}

impl Group {
    /// The group's entries split by the hunk they come from.
    fn hunks(&self) -> impl Iterator<Item = &[Entry]> {
        self.entries.chunk_by(|a, b| a.hunk == b.hunk)
    }

    /// The group's entries split where other lines interrupt them, as stretches of consecutive lines.
    fn runs(&self) -> impl Iterator<Item = &[Entry]> {
        self.entries.chunk_by(|a, b| a.hunk == b.hunk && a.line + 1 == b.line)
    }
}

/// Whether a stretch of lines outside any symbol changes something other than blank lines between symbols.
fn has_content(file: &FileDiff, run: &[Entry]) -> bool {
    run.iter()
        .any(|entry| entry.kind.is_change() && !entry.text(file).trim().is_empty())
}

fn is_changed(entries: &[Entry]) -> bool {
    entries.iter().any(|entry| entry.kind.is_change())
}

impl LineKind {
    fn is_change(self) -> bool {
        matches!(self, Self::Added | Self::Removed)
    }
}

/// Sorts every line of the diff under the symbol that owns it: context and added lines by the new version of
/// the file, removed lines by the old one.
fn group_lines(file: &FileDiff, before: &Outline, after: &Outline) -> Vec<Group> {
    let mut groups = Groups::default();

    for (hunk, lines) in file.hunks.iter().enumerate() {
        let mut last_groups: Vec<usize> = Vec::new();

        for (line, diff_line) in lines.lines.iter().enumerate() {
            let entry = |kind, old_number, new_number| Entry {
                hunk,
                line,
                kind,
                old_number,
                new_number,
            };

            last_groups = match diff_line.kind {
                LineKind::Removed => {
                    let removed = entry(LineKind::Removed, diff_line.old_number, None);

                    vec![groups.add(before.owner(diff_line.old_number), removed)]
                }
                LineKind::Added => {
                    let added = entry(LineKind::Added, None, diff_line.new_number);

                    vec![groups.add(after.owner(diff_line.new_number), added)]
                }
                LineKind::Context => {
                    let (old, new) = (before.owner(diff_line.old_number), after.owner(diff_line.new_number));

                    if old == new {
                        let context = entry(LineKind::Context, diff_line.old_number, diff_line.new_number);

                        vec![groups.add(new, context)]
                    } else {
                        let removed = entry(LineKind::Removed, diff_line.old_number, None);
                        let added = entry(LineKind::Added, None, diff_line.new_number);

                        vec![groups.add(old, removed), groups.add(new, added)]
                    }
                }
                // The marker belongs to the line it follows, wherever that went...
                LineKind::NoNewline => {
                    for &group in &last_groups {
                        groups.list[group].entries.push(entry(LineKind::NoNewline, None, None));
                    }

                    last_groups
                }
            };
        }
    }

    for group in &mut groups.list {
        group.entries = settle(&group.entries, file);
    }

    groups.list
}

/// Turns the lines a block of removals and a block of additions have in common at their ends back into context,
/// so a closing brace git aligned with another symbol's doesn't show up as removed and added again.
fn settle(entries: &[Entry], file: &FileDiff) -> Vec<Entry> {
    let mut settled = Vec::with_capacity(entries.len());

    for block in entries.chunk_by(|a, b| a.kind.is_change() == b.kind.is_change() && a.hunk == b.hunk) {
        if !block[0].kind.is_change() {
            settled.extend_from_slice(block);
            continue;
        }

        let mut removed: Vec<Entry> = block
            .iter()
            .filter(|entry| entry.kind == LineKind::Removed)
            .copied()
            .collect();
        let mut added: Vec<Entry> = block
            .iter()
            .filter(|entry| entry.kind == LineKind::Added)
            .copied()
            .collect();
        let same = |old: &Entry, new: &Entry| old.text(file) == new.text(file);

        let prefix = removed
            .iter()
            .zip(&added)
            .take_while(|(old, new)| same(old, new))
            .count();
        let suffix = removed[prefix..]
            .iter()
            .rev()
            .zip(added[prefix..].iter().rev())
            .take_while(|(old, new)| same(old, new))
            .count();

        let context = |old: &Entry, new: &Entry| Entry {
            kind: LineKind::Context,
            old_number: old.old_number,
            new_number: new.new_number,
            ..*new
        };

        settled.extend(
            removed
                .iter()
                .zip(&added)
                .take(prefix)
                .map(|(old, new)| context(old, new)),
        );
        settled.extend(removed.drain(prefix..removed.len() - suffix));
        settled.extend(added.drain(prefix..added.len() - suffix));
        settled.extend(
            removed
                .iter()
                .zip(&added)
                .skip(prefix)
                .map(|(old, new)| context(old, new)),
        );
    }

    settled
}

/// The groups in the order their first line appears in the diff.
#[derive(Default)]
struct Groups {
    list: Vec<Group>,
    positions: HashMap<Option<String>, usize>,
}

impl Groups {
    /// Adds the entry to the owner's group, starting it if needed, and returns the group's index.
    fn add(&mut self, owner: Option<String>, entry: Entry) -> usize {
        let index = *self.positions.entry(owner.clone()).or_insert_with(|| {
            self.list.push(Group {
                owner,
                entries: Vec::new(),
            });

            self.list.len() - 1
        });

        self.list[index].entries.push(entry);

        index
    }
}

fn changed(entries: &[Entry]) -> u32 {
    entries.iter().filter(|entry| entry.kind.is_change()).count() as u32
}

fn render_whole(hunk: &Hunk) -> String {
    let (old_before, new_before) = (hunk.old_before, hunk.new_before);

    let mut text = format!(
        "@@ -{} +{} @@\n",
        range(
            hunk.lines.iter().find_map(|line| line.old_number),
            hunk.lines.iter().filter(|line| line.old_number.is_some()).count() as u32,
            old_before
        ),
        range(
            hunk.lines.iter().find_map(|line| line.new_number),
            hunk.lines.iter().filter(|line| line.new_number.is_some()).count() as u32,
            new_before
        ),
    );

    for line in &hunk.lines {
        push_line(&mut text, line.kind, &line.text);
    }

    text
}

/// Writes entries of one hunk as a hunk of their own, with the header counting just those lines.
fn render(file: &FileDiff, entries: &[Entry]) -> String {
    let hunk = &file.hunks[entries[0].hunk];
    let first = entries[0].line;
    let has_old = |kind: LineKind| matches!(kind, LineKind::Context | LineKind::Removed);
    let has_new = |kind: LineKind| matches!(kind, LineKind::Context | LineKind::Added);

    // Lines of the file before the first entry, for a side that has no line in the hunk to start from...
    let skipped = &hunk.lines[..first];
    let old_before = hunk.old_before + skipped.iter().filter(|line| line.old_number.is_some()).count() as u32;
    let new_before = hunk.new_before + skipped.iter().filter(|line| line.new_number.is_some()).count() as u32;

    let old_lines = entries.iter().filter(|entry| has_old(entry.kind));
    let new_lines = entries.iter().filter(|entry| has_new(entry.kind));
    let old_start = old_lines.clone().next().and_then(|entry| entry.old_number);
    let new_start = new_lines.clone().next().and_then(|entry| entry.new_number);

    let mut text = format!(
        "@@ -{} +{} @@\n",
        range(old_start, old_lines.count() as u32, old_before),
        range(new_start, new_lines.count() as u32, new_before),
    );

    for entry in entries {
        push_line(&mut text, entry.kind, entry.text(file));
    }

    text
}

fn push_line(text: &mut String, kind: LineKind, line: &str) {
    text.push(match kind {
        LineKind::Context => ' ',
        LineKind::Added => '+',
        LineKind::Removed => '-',
        LineKind::NoNewline => '\\',
    });
    text.push_str(line);
    text.push('\n');
}

/// A hunk header range: where it starts and how many lines it covers, leaving out a count of one. A range
/// without lines starts at the line before the place it stands for, which is `before` lines into the file.
fn range(start: Option<u32>, count: u32, before: u32) -> String {
    match (start, count) {
        (Some(start), 1) => start.to_string(),
        (Some(start), count) if count > 1 => format!("{start},{count}"),
        _ => format!("{before},0"),
    }
}
