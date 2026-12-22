//! Reads unified diffs: the ones `git diff` writes, as stored in a round's snapshot, and the patches people bring, which
//! may come from other tools, inside e-mails, or cut short.

use serde::Serialize;

/// One file a diff changes, with how many lines it adds and removes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FileChange {
    /// The path after the change, or the old path when the file was deleted.
    pub path: String,
    /// The path before a rename.
    pub old_path: Option<String>,
    pub status: FileStatus,
    pub additions: u32,
    pub deletions: u32,
    pub binary: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
}

/// A file's part of a diff, with its hunks broken down line by line.
#[derive(Clone, Debug, PartialEq)]
pub struct FileDiff {
    /// The path after the change, or the old path when the file was deleted.
    pub path: String,
    /// The path before a rename.
    pub old_path: Option<String>,
    pub status: FileStatus,
    pub binary: bool,
    /// The header lines before the first hunk (`diff --git`, `rename from`, `Binary files`...), newline-terminated.
    pub header: String,
    pub hunks: Vec<Hunk>,
}

impl FileDiff {
    /// The path the file had before the change.
    pub fn before_path(&self) -> &str {
        self.old_path.as_deref().unwrap_or(&self.path)
    }

    pub fn additions(&self) -> u32 {
        self.count(LineKind::Added)
    }

    pub fn deletions(&self) -> u32 {
        self.count(LineKind::Removed)
    }

    fn count(&self, kind: LineKind) -> u32 {
        let lines = self.hunks.iter().flat_map(|hunk| &hunk.lines);

        lines.filter(|line| line.kind == kind).count() as u32
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hunk {
    /// How many lines of the old file come before the hunk.
    pub old_before: u32,
    /// How many lines of the new file come before the hunk.
    pub new_before: u32,
    /// What follows the ranges in the hunk's header: the last line before the hunk that starts a declaration, as git
    /// found it. Empty when there is none.
    pub heading: String,
    pub lines: Vec<DiffLine>,
}

/// A line of a hunk, with its place in the old and new versions of the file.
#[derive(Clone, Debug, PartialEq)]
pub struct DiffLine {
    pub kind: LineKind,
    /// The line without its `+`, `-` or space marker.
    pub text: String,
    /// The 1-based line number in the old file, for context and removed lines.
    pub old_number: Option<u32>,
    /// The 1-based line number in the new file, for context and added lines.
    pub new_number: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineKind {
    Context,
    Added,
    Removed,
    /// The `\ No newline at end of file` marker, which belongs to the line before it.
    NoNewline,
}

/// The files a diff changes, in the order the diff lists them.
pub fn files(diff: &str) -> Vec<FileChange> {
    parse(diff)
        .into_iter()
        .map(|file| FileChange {
            additions: file.additions(),
            deletions: file.deletions(),
            path: file.path,
            old_path: file.old_path,
            status: file.status,
            binary: file.binary,
        })
        .collect()
}

/// The highest line a hunk may start at. No code is that long, and the numbers come from whoever wrote the patch.
const LAST_LINE: u32 = 100_000_000;

/// Breaks a diff into files, hunks and numbered lines. What belongs to no file, such as the message of a commit, is
/// skipped.
pub fn parse(diff: &str) -> Vec<FileDiff> {
    let lines: Vec<&str> = diff.lines().collect();
    let mut files: Vec<FileDiff> = Vec::new();
    let mut open = OpenHunk::default();
    // Whether the lines are still the ones of the last file's header...
    let mut in_header = false;

    for (index, &line) in lines.iter().enumerate() {
        if open.is_unfinished() {
            let hunk = files.last_mut().and_then(|file| file.hunks.last_mut());

            if let Some((hunk, diff_line)) = hunk.zip(open.read(line)) {
                hunk.lines.push(diff_line);
                continue;
            }

            // The hunk was cut short, and the line starts something else...
            open = OpenHunk::default();
        }

        // The marker comes after the hunk's last line, once its counts are used up...
        if let Some(text) = line.strip_prefix('\\')
            && !in_header
            && let Some(hunk) = files.last_mut().and_then(|file| file.hunks.last_mut())
        {
            hunk.lines.push(DiffLine {
                kind: LineKind::NoNewline,
                text: text.to_owned(),
                old_number: None,
                new_number: None,
            });

            continue;
        }

        if let Some(names) = line.strip_prefix("diff --git ") {
            files.push(FileDiff::named(header_path(names)));
            in_header = true;
        }

        if let Some(names) = lines.get(index + 1).and_then(|next| side_names(line, next)) {
            // Only git writes a line before the names, so without it they start the file...
            if !in_header || files.last().is_none_or(|file| !file.hunks.is_empty()) {
                files.push(FileDiff::named(String::new()));
                in_header = true;
            }

            if let Some(file) = files.last_mut() {
                file.name(names);
            }
        }

        let Some(file) = files.last_mut() else { continue };

        if let Some((hunk, lengths)) = hunk_header(line) {
            // Hunks that follow something else than their file, as in a diff of merges, are left out...
            if in_header || !file.hunks.is_empty() {
                open = OpenHunk::of(&hunk, lengths);
                file.hunks.push(hunk);
                in_header = false;
            }

            continue;
        }

        if !in_header {
            continue;
        }

        if !is_header(line) {
            in_header = false;
            continue;
        }

        file.header.push_str(line);
        file.header.push('\n');

        if line.starts_with("new file mode ") {
            file.status = FileStatus::Added;
        } else if line.starts_with("deleted file mode ") {
            file.status = FileStatus::Deleted;
        } else if let Some(path) = line.strip_prefix("rename from ") {
            file.status = FileStatus::Renamed;
            file.old_path = Some(unquote(path));
        } else if let Some(path) = line.strip_prefix("rename to ") {
            file.path = unquote(path);
        } else if line.starts_with("Binary files ") || line == "GIT binary patch" {
            file.binary = true;
        }
    }

    files
}

impl FileDiff {
    fn named(path: String) -> Self {
        Self {
            path,
            old_path: None,
            status: FileStatus::Modified,
            binary: false,
            header: String::new(),
            hunks: Vec::new(),
        }
    }

    /// Takes the paths of the `---` and `+++` lines, which are clearer than the ones of `diff --git` and may be the only
    /// ones; none stands for `/dev/null`.
    fn name(&mut self, (old, new): (Option<String>, Option<String>)) {
        match (old, new) {
            (None, Some(new)) => {
                self.status = FileStatus::Added;
                self.path = new;
            }
            (Some(old), None) => {
                self.status = FileStatus::Deleted;
                self.path = old;
            }
            (Some(_), Some(new)) if self.old_path.is_none() => self.path = new,
            _ => {}
        }
    }
}

/// The hunk being read: how many lines its header still promises, and the numbers of the last ones read.
#[derive(Default)]
struct OpenHunk {
    old_left: u32,
    new_left: u32,
    old_number: u32,
    new_number: u32,
}

impl OpenHunk {
    fn of(hunk: &Hunk, (old, new): (u32, u32)) -> Self {
        Self {
            old_left: old,
            new_left: new,
            old_number: hunk.old_before,
            new_number: hunk.new_before,
        }
    }

    fn is_unfinished(&self) -> bool {
        self.old_left > 0 || self.new_left > 0
    }

    /// The next line of the hunk, or none when the line can't be one.
    fn read(&mut self, line: &str) -> Option<DiffLine> {
        let (kind, in_old, in_new) = match line.as_bytes().first() {
            Some(b'+') => (LineKind::Added, false, true),
            Some(b'-') => (LineKind::Removed, true, false),
            Some(b'\\') => (LineKind::NoNewline, false, false),
            // An editor may have taken the space out of an empty line...
            Some(b' ') | None => (LineKind::Context, true, true),
            Some(_) => return None,
        };

        if (in_old && self.old_left == 0) || (in_new && self.new_left == 0) {
            return None;
        }

        let next = |is_in: bool, left: &mut u32, number: &mut u32| {
            is_in.then(|| {
                *left -= 1;
                *number += 1;

                *number
            })
        };

        Some(DiffLine {
            kind,
            text: line.get(1..).unwrap_or_default().to_owned(),
            old_number: next(in_old, &mut self.old_left, &mut self.old_number),
            new_number: next(in_new, &mut self.new_left, &mut self.new_number),
        })
    }
}

/// Whether the line is one git writes between `diff --git` and the first hunk.
fn is_header(line: &str) -> bool {
    const STARTS: [&str; 15] = [
        "diff --git ",
        "index ",
        "old mode ",
        "new mode ",
        "new file mode ",
        "deleted file mode ",
        "similarity index ",
        "dissimilarity index ",
        "rename from ",
        "rename to ",
        "copy from ",
        "copy to ",
        "--- ",
        "+++ ",
        "Binary files ",
    ];

    line == "GIT binary patch" || STARTS.iter().any(|start| line.starts_with(start))
}

type Names = (Option<String>, Option<String>);

/// The paths in a `--- a/<path>` line followed by a `+++ b/<path>` one; none for the side that is `/dev/null`.
fn side_names(line: &str, next: &str) -> Option<Names> {
    // Other tools write the date of the file after a tab...
    let name = |line: &str| {
        let name = unquote(line.split('\t').next().unwrap_or_default().trim_end());

        (name != "/dev/null").then_some(name)
    };
    let (old, new) = (name(line.strip_prefix("--- ")?), name(next.strip_prefix("+++ ")?));

    // Git names the sides `a` and `b`, or by what they are, as in `i` for the index, unless it is told not to...
    let has_side = |name: &Option<String>| {
        name.as_ref()
            .is_none_or(|name| matches!(name.as_bytes(), [b'a' | b'b' | b'c' | b'i' | b'o' | b'w', b'/', ..]))
    };

    if has_side(&old) && has_side(&new) {
        let bare = |name: Option<String>| name.map(|name| name[2..].to_owned());

        return Some((bare(old), bare(new)));
    }

    Some((old, new))
}

/// Writes the files as git would, for a diff put together from others.
pub fn render(files: &[FileDiff]) -> String {
    let mut text = String::new();

    for file in files {
        text.push_str(&file.header);

        for hunk in &file.hunks {
            let count = |is_in: fn(&DiffLine) -> bool| hunk.lines.iter().filter(|line| is_in(line)).count() as u32;
            let (old, new) = (
                count(|line| line.old_number.is_some()),
                count(|line| line.new_number.is_some()),
            );
            // A range of zero lines starts at the line before it...
            let start = |before: u32, count: u32| if count == 0 { before } else { before + 1 };

            text.push_str(&format!(
                "@@ -{},{old} +{},{new} @@",
                start(hunk.old_before, old),
                start(hunk.new_before, new)
            ));

            if !hunk.heading.is_empty() {
                text.push(' ');
                text.push_str(&hunk.heading);
            }

            text.push('\n');

            for line in &hunk.lines {
                text.push(match line.kind {
                    LineKind::Context => ' ',
                    LineKind::Added => '+',
                    LineKind::Removed => '-',
                    LineKind::NoNewline => '\\',
                });
                text.push_str(&line.text);
                text.push('\n');
            }
        }
    }

    text
}

/// The path in a `diff --git a/<path> b/<path>` header, the side after the change.
fn header_path(names: &str) -> String {
    if let Some(quoted_new) = names.rfind(" \"b/").map(|index| &names[index + 1..]) {
        return strip_side(&unquote(quoted_new));
    }

    // Outside renames both sides name the same path, which tells where the two names split...
    if let Some(path) = names
        .len()
        .checked_sub(5)
        .filter(|length| length % 2 == 0)
        .and_then(|length| names.get(2..2 + length / 2))
        .filter(|path| names == format!("a/{path} b/{path}"))
    {
        return path.to_owned();
    }

    names
        .rsplit_once(" b/")
        .map_or_else(|| names.to_owned(), |(_, path)| path.to_owned())
}

fn strip_side(name: &str) -> String {
    name.strip_prefix("b/").unwrap_or(name).to_owned()
}

/// Undoes git's quoting of paths with special characters (`"tab\there"`, `"caf\303\251"`).
fn unquote(path: &str) -> String {
    let Some(inner) = path.strip_prefix('"').and_then(|path| path.strip_suffix('"')) else {
        return path.to_owned();
    };

    let mut bytes = Vec::with_capacity(inner.len());
    let mut chars = inner.bytes().peekable();

    while let Some(byte) = chars.next() {
        if byte != b'\\' {
            bytes.push(byte);
            continue;
        }

        match chars.next() {
            Some(b'a') => bytes.push(0x07),
            Some(b'b') => bytes.push(0x08),
            Some(b'f') => bytes.push(0x0c),
            Some(b'n') => bytes.push(b'\n'),
            Some(b'r') => bytes.push(b'\r'),
            Some(b't') => bytes.push(b'\t'),
            Some(b'v') => bytes.push(0x0b),
            Some(digit @ b'0'..=b'7') => {
                let mut value = u32::from(digit - b'0');

                for _ in 0..2 {
                    if let Some(next @ b'0'..=b'7') = chars.peek().copied() {
                        value = value * 8 + u32::from(next - b'0');
                        chars.next();
                    }
                }

                bytes.push(value as u8);
            }
            Some(other) => bytes.push(other),
            None => {}
        }
    }

    String::from_utf8_lossy(&bytes).into_owned()
}

/// An empty hunk from its `@@ -start,count +start,count @@ heading` header, and how many lines of the old and of the new
/// file it covers.
fn hunk_header(line: &str) -> Option<(Hunk, (u32, u32))> {
    let (ranges, heading) = line.strip_prefix("@@ -")?.split_once(" @@")?;
    let (old, new) = ranges.split_once(" +")?;
    let ((old_start, old), (new_start, new)) = (range(old)?, range(new)?);
    // A range of zero lines starts after the line it names, so the first line is one further...
    let before = |start: u32, count: u32| if count == 0 { start } else { start.saturating_sub(1) };

    let hunk = Hunk {
        old_before: before(old_start, old),
        new_before: before(new_start, new),
        // Git cuts a long one short, even in the middle of a character...
        heading: heading.trim().trim_end_matches(char::REPLACEMENT_CHARACTER).to_owned(),
        lines: Vec::new(),
    };

    Some((hunk, (old, new)))
}

/// The start and the length of a range; one without a count (`@@ -3 +3 @@`) covers a single line.
fn range(range: &str) -> Option<(u32, u32)> {
    let (start, count) = match range.split_once(',') {
        Some((start, count)) => (start.parse().ok()?, count.parse().ok()?),
        None => (range.parse().ok()?, 1),
    };

    (start <= LAST_LINE && count <= LAST_LINE).then_some((start, count))
}
