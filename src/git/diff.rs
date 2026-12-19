//! Reads the unified diffs `git diff` writes, as stored in a round's snapshot.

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

/// Breaks a diff into files, hunks and numbered lines.
pub fn parse(diff: &str) -> Vec<FileDiff> {
    let mut files: Vec<FileDiff> = Vec::new();
    let mut old_lines_left = 0;
    let mut new_lines_left = 0;
    let mut old_number = 0;
    let mut new_number = 0;

    for line in diff.lines() {
        if old_lines_left > 0 || new_lines_left > 0 {
            let Some(hunk) = files.last_mut().and_then(|file| file.hunks.last_mut()) else {
                break;
            };

            let (kind, old, new) = match line.as_bytes().first() {
                Some(b'+') => {
                    new_lines_left -= 1;
                    new_number += 1;

                    (LineKind::Added, None, Some(new_number))
                }
                Some(b'-') => {
                    old_lines_left -= 1;
                    old_number += 1;

                    (LineKind::Removed, Some(old_number), None)
                }
                Some(b'\\') => (LineKind::NoNewline, None, None),
                _ => {
                    old_lines_left -= 1;
                    new_lines_left -= 1;
                    old_number += 1;
                    new_number += 1;

                    (LineKind::Context, Some(old_number), Some(new_number))
                }
            };

            hunk.lines.push(DiffLine {
                kind,
                text: line.get(1..).unwrap_or_default().to_owned(),
                old_number: old,
                new_number: new,
            });

            continue;
        }

        // The marker comes after the hunk's last line, once its counts are used up...
        if let Some(text) = line.strip_prefix('\\')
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
            files.push(FileDiff {
                path: header_path(names),
                old_path: None,
                status: FileStatus::Modified,
                binary: false,
                header: String::new(),
                hunks: Vec::new(),
            });
        }

        let Some(file) = files.last_mut() else { continue };

        if let Some((old, new)) = hunk_lengths(line) {
            let (old_start, new_start) = hunk_starts(line).unwrap_or((1, 1));

            old_lines_left = old;
            new_lines_left = new;
            // A range of zero lines starts after the line it names, so the first line is one further...
            old_number = if old == 0 { old_start } else { old_start - 1 };
            new_number = if new == 0 { new_start } else { new_start - 1 };
            file.hunks.push(Hunk {
                old_before: old_number,
                new_before: new_number,
                lines: Vec::new(),
            });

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
        } else if line.starts_with("Binary files ") {
            file.binary = true;
        }
    }

    files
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

/// The old and new line counts of a `@@ -start,count +start,count @@` hunk header.
fn hunk_lengths(line: &str) -> Option<(u32, u32)> {
    let ranges = line.strip_prefix("@@ -")?.split(" @@").next()?;
    let (old, new) = ranges.split_once(" +")?;

    Some((range_length(old)?, range_length(new)?))
}

/// The old and new first lines of a `@@ -start,count +start,count @@` hunk header.
fn hunk_starts(line: &str) -> Option<(u32, u32)> {
    let ranges = line.strip_prefix("@@ -")?.split(" @@").next()?;
    let (old, new) = ranges.split_once(" +")?;
    let start = |range: &str| range.split(',').next()?.parse().ok();

    Some((start(old)?, start(new)?))
}

/// A range without a count (`@@ -3 +3 @@`) covers a single line.
fn range_length(range: &str) -> Option<u32> {
    match range.split_once(',') {
        Some((_, count)) => count.parse().ok(),
        None => Some(1),
    }
}
