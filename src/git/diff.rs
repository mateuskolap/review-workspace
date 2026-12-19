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

/// The files a diff changes, in the order the diff lists them.
pub fn files(diff: &str) -> Vec<FileChange> {
    let mut files: Vec<FileChange> = Vec::new();
    let mut old_lines_left = 0;
    let mut new_lines_left = 0;

    for line in diff.lines() {
        if old_lines_left > 0 || new_lines_left > 0 {
            let Some(file) = files.last_mut() else { break };

            match line.as_bytes().first() {
                Some(b'+') => {
                    file.additions += 1;
                    new_lines_left -= 1;
                }
                Some(b'-') => {
                    file.deletions += 1;
                    old_lines_left -= 1;
                }
                Some(b'\\') => {}
                _ => {
                    old_lines_left -= 1;
                    new_lines_left -= 1;
                }
            }

            continue;
        }

        if let Some(names) = line.strip_prefix("diff --git ") {
            files.push(FileChange {
                path: header_path(names),
                old_path: None,
                status: FileStatus::Modified,
                additions: 0,
                deletions: 0,
                binary: false,
            });

            continue;
        }

        let Some(file) = files.last_mut() else { continue };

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
        } else if let Some((old, new)) = hunk_lengths(line) {
            old_lines_left = old;
            new_lines_left = new;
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

/// A range without a count (`@@ -3 +3 @@`) covers a single line.
fn range_length(range: &str) -> Option<u32> {
    match range.split_once(',') {
        Some((_, count)) => count.parse().ok(),
        None => Some(1),
    }
}
