//! A change that comes as a patch, with nothing else of the code: what it says about each file, and what changed from one
//! patch to the next.

use std::collections::BTreeSet;
use std::fmt::Write;

use laravel::time::{Timestamp, fmt::rfc2822};
use similar::{Algorithm, DiffOp, DiffTag, capture_diff_slices, group_diff_ops};

use super::diff::{self, DiffLine, FileDiff, FileStatus, Hunk, LineKind};

/// Files longer than this are not put together from their pieces, as every line up to the last known one takes memory.
const LONGEST_FILE: usize = 500_000;

/// How many unchanged lines go around a change, as in git.
const CONTEXT: usize = 3;

/// A patch as the reviewer brought it: one diff for each file, even when it comes as a series of commits.
#[derive(Debug)]
pub struct Patch {
    /// The first line of the commit's message, when `git format-patch` made the patch: the first one's, in a series.
    pub subject: Option<String>,
    /// When the last of its commits was made, when it says so.
    pub made_at: Option<Timestamp>,
    files: Vec<PatchedFile>,
}

#[derive(Clone, Debug)]
struct PatchedFile {
    diff: FileDiff,
    /// None for a file without lines to read, such as a binary one, or whose lines don't fit together.
    lines: Option<FileLines>,
}

/// A file that changed, with what is known of its two versions.
#[derive(Clone, Debug)]
pub struct ChangedFile {
    pub diff: FileDiff,
    /// Before and after the change.
    pub versions: Option<[KnownLines; 2]>,
}

/// What is known of a version of a file.
#[derive(Clone, Debug, PartialEq)]
pub struct KnownLines {
    /// The file's lines up to the last known one, with none for the ones the patch doesn't show.
    pub lines: Vec<Option<String>>,
    /// The declarations that come before a stretch of known lines, as the hunk's header tells them, by the index of the
    /// first line of the stretch.
    pub headings: Vec<(usize, String)>,
    /// Whether the lines are the whole file, as for one the patch creates.
    pub is_whole: bool,
}

impl KnownLines {
    /// The whole file, when it is known.
    pub fn text(&self) -> Option<String> {
        if !self.is_whole {
            return None;
        }

        self.lines
            .iter()
            .map(|line| Some(format!("{}\n", line.as_ref()?)))
            .collect()
    }
}

/// The changes as one diff.
pub fn diff_of(files: &[ChangedFile]) -> String {
    let files: Vec<FileDiff> = files.iter().map(|file| file.diff.clone()).collect();

    diff::render(&files)
}

impl Patch {
    /// Reads a patch, or none when there is no change to a file in the text.
    pub fn read(text: &str) -> Option<Self> {
        let mut files: Vec<PatchedFile> = Vec::new();

        for file in diff::parse(text) {
            // In a series, a commit goes on from the file as the ones before it left it...
            let is_merged = files
                .iter_mut()
                .rev()
                .find(|earlier| earlier.diff.path == *file.before_path() && file.status != FileStatus::Added)
                .is_some_and(|earlier| earlier.go_on(&file));

            if !is_merged {
                files.push(PatchedFile {
                    lines: FileLines::of(&file),
                    diff: file,
                });
            }
        }

        // What one commit does and another undoes leaves nothing to review...
        files.retain(|file| !file.diff.header.is_empty() || !file.diff.hunks.is_empty());

        if files.is_empty() {
            return None;
        }

        let (subject, made_at) = message(text);

        Some(Self {
            subject,
            made_at,
            files,
        })
    }

    /// The patch as one diff.
    pub fn diff(&self) -> String {
        diff_of(&self.changes())
    }

    /// The paths of the files it changes.
    pub fn paths(&self) -> Vec<String> {
        self.files.iter().map(|file| file.diff.path.clone()).collect()
    }

    /// Everything the patch changes.
    pub fn changes(&self) -> Vec<ChangedFile> {
        self.files.iter().map(PatchedFile::change).collect()
    }

    /// What this patch changes in the code as the `earlier` one left it. Both start from the same code, so what the
    /// earlier one did and this one doesn't is a change too. When a file didn't stay the same under them, as after a
    /// rebase, what is left is what this patch does to it and the earlier one didn't.
    pub fn since(&self, earlier: &Self) -> Vec<ChangedFile> {
        let mut left: Vec<&PatchedFile> = earlier.files.iter().collect();
        let mut changes = Vec::new();

        for file in &self.files {
            let same_base = left.iter().position(|other| {
                other.diff.before_path() == file.diff.before_path() && other.is_added() == file.is_added()
            });
            let found = same_base.or_else(|| left.iter().position(|other| other.diff.path == file.diff.path));

            match found.map(|index| left.remove(index)) {
                Some(other) => changes.extend(file.since(other)),
                None => changes.push(file.change()),
            }
        }

        changes.extend(left.into_iter().map(PatchedFile::undone));

        changes
    }
}

impl PatchedFile {
    fn is_added(&self) -> bool {
        self.diff.status == FileStatus::Added
    }

    fn change(&self) -> ChangedFile {
        ChangedFile {
            diff: self.diff.clone(),
            versions: self.lines.as_ref().map(|lines| {
                let is_added = self.is_added();
                let is_deleted = self.diff.status == FileStatus::Deleted;

                // A file that comes or goes is all in the patch, and there is nothing of it on the other side...
                [
                    lines.known(&lines.base, is_added || is_deleted),
                    lines.known(&lines.now, is_added || is_deleted),
                ]
            }),
        }
    }

    /// Adds what the next commit of the series does to the file, or leaves it as it is when that doesn't fit.
    fn go_on(&mut self, next: &FileDiff) -> bool {
        if self.diff.binary || next.binary {
            return false;
        }

        // One that was only renamed, or created empty, has no lines yet...
        let mut lines = self.lines.clone().unwrap_or_else(|| FileLines::empty(self.is_added()));

        if !lines.apply(next) {
            return false;
        }

        let old_path = (!self.is_added()).then(|| self.diff.before_path().to_owned());
        let path = (next.status != FileStatus::Deleted).then(|| next.path.clone());

        self.diff = match (&old_path, &path) {
            // It came and went...
            (None, None) => FileDiff {
                header: String::new(),
                hunks: Vec::new(),
                ..self.diff.clone()
            },
            _ => between(old_path.as_deref(), path.as_deref(), &lines.base, &lines.now),
        };
        self.lines = Some(lines);

        true
    }

    /// What changed in the file since an earlier patch, or none when nothing did.
    fn since(&self, earlier: &Self) -> Option<ChangedFile> {
        if self.diff == earlier.diff {
            return None;
        }

        if self.is_added() == earlier.is_added()
            && !has_another_base(&self.diff, &earlier.diff)
            && let (Some(old), Some(new)) = (&earlier.lines, &self.lines)
            && let Some((old, new)) = FileLines::on_same_base(old, new)
        {
            let path = |file: &Self| (file.diff.status != FileStatus::Deleted).then(|| file.diff.path.clone());
            let (old_path, new_path) = (path(earlier), path(self));

            if old.now == new.now && old_path == new_path {
                return None;
            }

            let is_whole = [earlier, self]
                .iter()
                .any(|file| matches!(file.diff.status, FileStatus::Added | FileStatus::Deleted));

            return Some(ChangedFile {
                diff: between(old_path.as_deref(), new_path.as_deref(), &old.now, &new.now),
                versions: Some([old.known(&old.now, is_whole), new.known(&new.now, is_whole)]),
            });
        }

        let changed = |hunk: &Hunk| -> Vec<(bool, String)> {
            hunk.lines
                .iter()
                .filter(|line| matches!(line.kind, LineKind::Added | LineKind::Removed))
                .map(|line| (line.kind == LineKind::Added, line.text.clone()))
                .collect()
        };
        let known: Vec<_> = earlier.diff.hunks.iter().map(changed).collect();
        let mut change = self.change();
        change.diff.hunks.retain(|hunk| !known.contains(&changed(hunk)));

        (!change.diff.hunks.is_empty() || self.diff.hunks.is_empty()).then_some(change)
    }

    /// The file going back to what it was before the patch.
    fn undone(&self) -> ChangedFile {
        let path = (self.diff.status != FileStatus::Deleted).then_some(self.diff.path.as_str());
        let old_path = (!self.is_added()).then(|| self.diff.before_path());

        let Some(lines) = &self.lines else {
            let mut diff = FileDiff {
                binary: self.diff.binary,
                ..between(path, old_path, &[], &[])
            };

            if self.diff.binary {
                diff.header.push_str("GIT binary patch\n");
            }

            return ChangedFile { diff, versions: None };
        };
        let is_whole = path.is_none() || old_path.is_none();

        ChangedFile {
            diff: between(path, old_path, &lines.now, &lines.base),
            versions: Some([lines.known(&lines.now, is_whole), lines.known(&lines.base, is_whole)]),
        }
    }
}

/// Whether two diffs of a file say they start from different versions of it, by the ids git gives them.
fn has_another_base(a: &FileDiff, b: &FileDiff) -> bool {
    let base = |file: &FileDiff| {
        file.header.lines().find_map(|line| {
            line.strip_prefix("index ")?
                .split_once("..")
                .map(|(old, _)| old.to_owned())
        })
    };

    // Each may be cut at its own length...
    match (base(a), base(b)) {
        (Some(a), Some(b)) => !a.starts_with(&b) && !b.starts_with(&a),
        _ => false,
    }
}

/// A line of a file as far as the patch tells.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    /// None when no hunk shows it.
    text: Option<String>,
    /// Its index in the file before the patch, unless the patch adds it.
    base: Option<usize>,
}

/// A file before and after a patch. The lines no hunk shows are the same in both, whatever they are.
#[derive(Clone, Debug)]
struct FileLines {
    base: Vec<Line>,
    now: Vec<Line>,
    /// The headings of the hunks, by the index in the base of the first line they come before.
    headings: Vec<(usize, String)>,
    /// Whether the file has nothing beyond its known lines, as one the patch creates.
    is_closed: bool,
}

impl FileLines {
    fn of(file: &FileDiff) -> Option<Self> {
        if file.binary || file.hunks.is_empty() {
            return None;
        }

        let mut lines = Self::empty(file.status == FileStatus::Added);

        lines.apply(file).then_some(lines)
    }

    fn empty(is_closed: bool) -> Self {
        Self {
            base: Vec::new(),
            now: Vec::new(),
            headings: Vec::new(),
            is_closed,
        }
    }

    /// Changes the lines as the diff says, or tells that it doesn't fit them, which leaves them of no use.
    fn apply(&mut self, file: &FileDiff) -> bool {
        let mut result: Vec<Line> = Vec::with_capacity(self.now.len());
        let mut next = 0;

        for hunk in &file.hunks {
            let start = hunk.old_before as usize;
            let covered = hunk.lines.iter().filter(|line| line.old_number.is_some()).count();

            if start < next || !self.reach(start + covered) {
                return false;
            }

            result.extend_from_slice(&self.now[next..start]);
            next = start;

            if !hunk.heading.is_empty()
                && let Some(base) = self.now[start..].iter().find_map(|line| line.base)
                && self.headings.iter().all(|(known, _)| *known != base)
            {
                self.headings.push((base, hunk.heading.clone()));
            }

            for line in &hunk.lines {
                match line.kind {
                    LineKind::Added => result.push(Line {
                        text: Some(line.text.clone()),
                        base: None,
                    }),
                    LineKind::Context | LineKind::Removed => {
                        if !self.learn(next, &line.text) {
                            return false;
                        }

                        if line.kind == LineKind::Context {
                            result.push(self.now[next].clone());
                        }

                        next += 1;
                    }
                    LineKind::NoNewline => {}
                }
            }
        }

        result.extend_from_slice(&self.now[next..]);
        self.now = result;
        self.headings.sort();

        true
    }

    /// Makes room for the first `length` lines, or tells that the file doesn't have as many.
    fn reach(&mut self, length: usize) -> bool {
        if length <= self.now.len() {
            return true;
        }

        if self.is_closed || length > LONGEST_FILE {
            return false;
        }

        while self.now.len() < length {
            let line = Line {
                text: None,
                base: Some(self.base.len()),
            };

            self.base.push(line.clone());
            self.now.push(line);
        }

        true
    }

    /// Takes the text of a line, or tells that it is known to be another.
    fn learn(&mut self, index: usize, text: &str) -> bool {
        let line = &mut self.now[index];

        match &line.text {
            Some(known) => known == text,
            None => {
                line.text = Some(text.to_owned());

                if let Some(base) = line.base {
                    self.base[base].text = Some(text.to_owned());
                }

                true
            }
        }
    }

    /// Two changes of the same file, each knowing what the other tells of it, or none when they start from different
    /// versions of it.
    fn on_same_base(a: &Self, b: &Self) -> Option<(Self, Self)> {
        let (mut a, mut b) = (a.clone(), b.clone());

        if a.is_closed != b.is_closed {
            return None;
        }

        a.grow(b.base.len());
        b.grow(a.base.len());

        for index in 0..a.base.len() {
            match (&a.base[index].text, &b.base[index].text) {
                (Some(old), Some(new)) if old != new => return None,
                (Some(text), None) => b.base[index].text = Some(text.clone()),
                (None, Some(text)) => a.base[index].text = Some(text.clone()),
                _ => {}
            }
        }

        let headings: BTreeSet<(usize, String)> = a.headings.iter().chain(&b.headings).cloned().collect();

        for lines in [&mut a, &mut b] {
            lines.headings = headings.iter().cloned().collect();

            for line in &mut lines.now {
                if let (None, Some(base)) = (&line.text, line.base) {
                    line.text.clone_from(&lines.base[base].text);
                }
            }
        }

        Some((a, b))
    }

    /// Adds the unknown lines up to `length` lines of the base.
    fn grow(&mut self, length: usize) {
        for index in self.base.len()..length {
            let line = Line {
                text: None,
                base: Some(index),
            };

            self.base.push(line.clone());
            self.now.push(line);
        }
    }

    fn known(&self, version: &[Line], is_whole: bool) -> KnownLines {
        let mut headings: Vec<(usize, String)> = Vec::new();

        for (base, heading) in &self.headings {
            // The line the heading came before may be gone, and what follows it takes its place...
            let place = version
                .iter()
                .position(|line| line.base.is_some_and(|line| line >= *base))
                .unwrap_or(version.len());
            // ...along with the new lines right before it, which belong to the same stretch.
            let start = version[..place]
                .iter()
                .rposition(|line| line.base.is_some())
                .map_or(0, |last| last + 1);

            headings.push((start, self.renamed(heading, *base, version)));
        }

        KnownLines {
            lines: version.iter().map(|line| line.text.clone()).collect(),
            headings,
            is_whole,
        }
    }

    /// The declaration a heading names, as it is in this version: an earlier part of the patch may have changed it.
    fn renamed(&self, heading: &str, before: usize, version: &[Line]) -> String {
        let is_heading = |line: &Line| {
            line.text
                .as_ref()
                .is_some_and(|text| text.trim_start().starts_with(heading.trim_end()))
        };
        let Some(declared) = self.base[..before.min(self.base.len())].iter().rposition(is_heading) else {
            return heading.to_owned();
        };

        if version.iter().any(|line| line.base == Some(declared)) {
            return heading.to_owned();
        }

        let indent = |text: &str| text.len() - text.trim_start().len();
        let depth = self.base[declared].text.as_deref().map_or(0, indent);
        let end = version
            .iter()
            .position(|line| line.base.is_some_and(|line| line > declared))
            .unwrap_or(version.len());

        version[..end]
            .iter()
            .rev()
            .take_while(|line| line.base.is_none())
            .filter_map(|line| line.text.as_deref())
            .filter(|text| indent(text) == depth)
            .map(|text| (in_common(text.trim(), heading), text.trim()))
            .filter(|(length, _)| *length > 0)
            .max_by_key(|(length, _)| *length)
            .map_or_else(|| heading.to_owned(), |(_, text)| text.to_owned())
    }
}

/// How much of the start of two declarations is the same.
fn in_common(a: &str, b: &str) -> usize {
    a.chars().zip(b.chars()).take_while(|(a, b)| a == b).count()
}

/// The diff that takes a file from one version to another, as git would write it. Without a path, it isn't there.
fn between(old_path: Option<&str>, new_path: Option<&str>, old: &[Line], new: &[Line]) -> FileDiff {
    let path = new_path.or(old_path).unwrap_or_default().to_owned();
    let status = match (old_path, new_path) {
        (None, _) => FileStatus::Added,
        (_, None) => FileStatus::Deleted,
        (Some(old), Some(new)) if old != new => FileStatus::Renamed,
        _ => FileStatus::Modified,
    };
    let hunks = if old == new { Vec::new() } else { hunks(old, new) };
    let old_name = old_path.unwrap_or(&path);

    let mut header = format!("diff --git {} {}\n", quoted("a/", old_name), quoted("b/", &path));

    match status {
        FileStatus::Added => header.push_str("new file mode 100644\n"),
        FileStatus::Deleted => header.push_str("deleted file mode 100644\n"),
        FileStatus::Renamed => {
            let _ = writeln!(
                header,
                "rename from {}\nrename to {}",
                quoted("", old_name),
                quoted("", &path)
            );
        }
        FileStatus::Modified => {}
    }

    if !hunks.is_empty() {
        let side = |prefix, path: Option<&str>| path.map_or("/dev/null".to_owned(), |path| quoted(prefix, path));
        let _ = writeln!(header, "--- {}\n+++ {}", side("a/", old_path), side("b/", new_path));
    } else if status == FileStatus::Modified {
        header.clear();
    }

    FileDiff {
        old_path: (status == FileStatus::Renamed).then(|| old_name.to_owned()),
        path,
        status,
        binary: false,
        header,
        hunks,
    }
}

/// A path as git writes it, between quotes when it has something that would end it.
fn quoted(side: &str, path: &str) -> String {
    let is_plain = |char: char| !char.is_control() && char != '"' && char != '\\';

    if path.chars().all(is_plain) {
        return format!("{side}{path}");
    }

    let escaped: String = path
        .chars()
        .map(|char| match char {
            '"' | '\\' => format!("\\{char}"),
            char if char.is_control() => format!("\\{:03o}", u32::from(char)),
            char => char.to_string(),
        })
        .collect();

    format!("\"{side}{escaped}\"")
}

fn hunks(old: &[Line], new: &[Line]) -> Vec<Hunk> {
    // Lines nobody knows are the same when they are the same line of the base...
    let key = |line: &Line| match &line.text {
        Some(text) => (Some(text.clone()), None),
        None => (None, line.base),
    };
    let old_keys: Vec<_> = old.iter().map(key).collect();
    let new_keys: Vec<_> = new.iter().map(key).collect();
    let ops = capture_diff_slices(Algorithm::Histogram, &old_keys, &new_keys);

    group_diff_ops(ops, CONTEXT)
        .iter()
        .flat_map(|group| known_hunks(group, old, new))
        .collect()
}

/// A group of changes as hunks, which stop where the lines are not known.
fn known_hunks(group: &[DiffOp], old: &[Line], new: &[Line]) -> Vec<Hunk> {
    let mut hunks: Vec<Hunk> = Vec::new();
    let mut open: Option<Hunk> = None;
    let is_change = |hunk: &Hunk| hunk.lines.iter().any(|line| line.kind != LineKind::Context);

    let mut add = |kind, old_index: usize, new_index: usize| {
        let line = if kind == LineKind::Removed {
            &old[old_index]
        } else {
            &new[new_index]
        };
        let Some(text) = &line.text else {
            hunks.extend(open.take().filter(is_change));
            return;
        };

        let hunk = open.get_or_insert_with(|| Hunk {
            old_before: old_index as u32,
            new_before: new_index as u32,
            heading: String::new(),
            lines: Vec::new(),
        });

        hunk.lines.push(DiffLine {
            kind,
            text: text.clone(),
            old_number: (kind != LineKind::Added).then_some(old_index as u32 + 1),
            new_number: (kind != LineKind::Removed).then_some(new_index as u32 + 1),
        });
    };

    for op in group {
        let (tag, old_range, new_range) = op.as_tag_tuple();

        if tag == DiffTag::Equal {
            for (old_index, new_index) in old_range.zip(new_range) {
                add(LineKind::Context, old_index, new_index);
            }

            continue;
        }

        for old_index in old_range.clone() {
            add(LineKind::Removed, old_index, new_range.start);
        }

        for new_index in new_range {
            add(LineKind::Added, old_range.end, new_index);
        }
    }

    hunks.extend(open.take().filter(is_change));

    hunks
}

/// The subject of the first commit and the date of the last one, from the headers of the e-mails `git format-patch`
/// writes.
fn message(text: &str) -> (Option<String>, Option<Timestamp>) {
    let mut subject: Option<String> = None;
    let mut made_at = None;
    let mut lines = text.lines().peekable();

    while let Some(line) = lines.next() {
        if !is_mail_start(line) {
            continue;
        }

        while let Some(line) = lines.next().filter(|line| !line.is_empty()) {
            // A long header goes on in the lines that start with a space...
            let mut value = line.to_owned();

            while let Some(rest) = lines.next_if(|next| next.starts_with([' ', '\t'])) {
                value.push(' ');
                value.push_str(rest.trim_start());
            }

            if let Some(date) = value.strip_prefix("Date: ") {
                made_at = rfc2822::parse(date.trim())
                    .ok()
                    .map(|date| date.timestamp())
                    .or(made_at);
            } else if let Some(title) = value.strip_prefix("Subject: ")
                && subject.is_none()
            {
                subject = Some(without_tag(&decoded(title))).filter(|title| !title.is_empty());
            }
        }
    }

    (subject, made_at)
}

/// The `From <commit> Mon Sep 17 00:00:00 2001` line each e-mail starts with.
fn is_mail_start(line: &str) -> bool {
    line.strip_prefix("From ")
        .and_then(|rest| rest.split_once(' '))
        .is_some_and(|(commit, _)| commit.len() >= 40 && commit.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

/// The subject without the `[PATCH 1/3]` git puts before it.
fn without_tag(subject: &str) -> String {
    let subject = subject.trim();

    subject
        .strip_prefix('[')
        .and_then(|rest| rest.split_once(']'))
        .filter(|(tag, _)| tag.contains("PATCH"))
        .map_or(subject, |(_, title)| title.trim())
        .to_owned()
}

/// Undoes the `=?UTF-8?q?...?=` git writes for a header with accents.
fn decoded(header: &str) -> String {
    let mut text = String::new();
    let mut rest = header;
    let mut follows_word = false;

    while let Some((before, word)) = rest.split_once("=?") {
        let mut parts = word.splitn(3, '?');
        let (Some(charset), Some(encoding), Some(content)) = (parts.next(), parts.next(), parts.next()) else {
            break;
        };
        let Some((content, after)) = content.split_once("?=") else {
            break;
        };

        if !charset.eq_ignore_ascii_case("utf-8") || !encoding.eq_ignore_ascii_case("q") {
            return header.to_owned();
        }

        // The space between two of them is only there to break the line...
        if !(follows_word && before.trim().is_empty()) {
            text.push_str(before);
        }

        text.push_str(&unescaped(content));
        rest = after;
        follows_word = true;
    }

    text.push_str(rest);

    text
}

fn unescaped(content: &str) -> String {
    let mut bytes = Vec::with_capacity(content.len());
    let mut rest = content.as_bytes();

    while let Some((&byte, after)) = rest.split_first() {
        rest = after;

        match byte {
            b'_' => bytes.push(b' '),
            b'=' => {
                let code = after
                    .get(..2)
                    .and_then(|code| std::str::from_utf8(code).ok())
                    .and_then(|code| u8::from_str_radix(code, 16).ok());

                match code {
                    Some(code) => {
                        bytes.push(code);
                        rest = &after[2..];
                    }
                    None => bytes.push(byte),
                }
            }
            byte => bytes.push(byte),
        }
    }

    String::from_utf8_lossy(&bytes).into_owned()
}
