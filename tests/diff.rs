use app::git::diff::{FileChange, FileStatus, LineKind, files, parse, render};

fn change(path: &str, status: FileStatus, additions: u32, deletions: u32) -> FileChange {
    FileChange {
        path: path.to_owned(),
        old_path: None,
        status,
        additions,
        deletions,
        binary: false,
    }
}

#[test]
fn added_modified_and_deleted_files_are_counted() {
    let diff = "\
diff --git a/src/new.rs b/src/new.rs
new file mode 100644
index 0000000..1111111
--- /dev/null
+++ b/src/new.rs
@@ -0,0 +1,2 @@
+pub fn new() {}
+
diff --git a/src/lib.rs b/src/lib.rs
index 2222222..3333333 100644
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,3 +1,3 @@
 pub fn one() {}
-pub fn two() {}
+pub fn two() -> u8 { 2 }
 pub fn three() {}
@@ -10 +10,2 @@ impl Thing {
-    old
+    new
+    newer
diff --git a/src/old.rs b/src/old.rs
deleted file mode 100644
index 4444444..0000000
--- a/src/old.rs
+++ /dev/null
@@ -1 +0,0 @@
-pub fn old() {}
";

    assert_eq!(
        files(diff),
        [
            change("src/new.rs", FileStatus::Added, 2, 0),
            change("src/lib.rs", FileStatus::Modified, 3, 2),
            change("src/old.rs", FileStatus::Deleted, 0, 1),
        ]
    );
}

#[test]
fn content_that_looks_like_diff_headers_is_counted_as_lines() {
    let diff = "\
diff --git a/schema.sql b/schema.sql
index 1111111..2222222 100644
--- a/schema.sql
+++ b/schema.sql
@@ -1,2 +1,2 @@
--- a comment
+++ counter
 select 1;
\\ No newline at end of file
";

    assert_eq!(files(diff), [change("schema.sql", FileStatus::Modified, 1, 1)]);
}

#[test]
fn renames_keep_the_old_path() {
    let diff = "\
diff --git a/src/before.rs b/src/after.rs
similarity index 100%
rename from src/before.rs
rename to src/after.rs
diff --git a/my notes.md b/notes/my notes.md
similarity index 80%
rename from my notes.md
rename to notes/my notes.md
index 1111111..2222222 100644
--- a/my notes.md
+++ b/notes/my notes.md
@@ -1 +1 @@
-old
+new
";

    let renamed = files(diff);

    assert_eq!(renamed[0].path, "src/after.rs");
    assert_eq!(renamed[0].old_path.as_deref(), Some("src/before.rs"));
    assert_eq!(renamed[0].status, FileStatus::Renamed);
    assert_eq!((renamed[0].additions, renamed[0].deletions), (0, 0));

    assert_eq!(renamed[1].path, "notes/my notes.md");
    assert_eq!(renamed[1].old_path.as_deref(), Some("my notes.md"));
    assert_eq!((renamed[1].additions, renamed[1].deletions), (1, 1));
}

#[test]
fn binary_files_and_mode_changes_are_listed_without_lines() {
    let diff = "\
diff --git a/logo with space.png b/logo with space.png
new file mode 100644
index 0000000..1111111
Binary files /dev/null and b/logo with space.png differ
diff --git a/bin/run b/bin/run
old mode 100644
new mode 100755
";

    let changed = files(diff);

    assert_eq!(changed[0].path, "logo with space.png");
    assert_eq!(changed[0].status, FileStatus::Added);
    assert!(changed[0].binary);

    assert_eq!(changed[1], change("bin/run", FileStatus::Modified, 0, 0));
}

#[test]
fn quoted_paths_are_unquoted() {
    let diff = "\
diff --git \"a/tab\\there.txt\" \"b/tab\\there.txt\"
new file mode 100644
index 0000000..1111111
--- /dev/null
+++ \"b/tab\\there.txt\"
@@ -0,0 +1 @@
+x
diff --git \"a/caf\\303\\251.txt\" \"b/caf\\303\\251.txt\"
index 1111111..2222222 100644
--- \"a/caf\\303\\251.txt\"
+++ \"b/caf\\303\\251.txt\"
@@ -1 +1 @@
-a
+b
";

    let changed = files(diff);

    assert_eq!(changed[0].path, "tab\there.txt");
    assert_eq!(changed[1].path, "café.txt");
}

#[test]
fn an_empty_diff_has_no_files() {
    assert!(files("").is_empty());
}

#[test]
fn parsed_hunks_number_every_line_on_both_sides() {
    let diff = "\
diff --git a/src/lib.rs b/src/lib.rs
index 2222222..3333333 100644
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -3,3 +3,3 @@ fn before() {
 keep
-old
+new
 end
@@ -20,0 +21,2 @@
+added one
+added two
\\ No newline at end of file
";

    let [file] = parse(diff).try_into().expect("one file");
    let [first, second] = file.hunks.as_slice() else {
        panic!("two hunks");
    };

    let numbered: Vec<_> = first
        .lines
        .iter()
        .map(|line| (line.kind, line.text.as_str(), line.old_number, line.new_number))
        .collect();

    assert_eq!(
        numbered,
        [
            (LineKind::Context, "keep", Some(3), Some(3)),
            (LineKind::Removed, "old", Some(4), None),
            (LineKind::Added, "new", None, Some(4)),
            (LineKind::Context, "end", Some(5), Some(5)),
        ]
    );

    // A hunk that removes nothing sits after the line named in its header...
    assert_eq!((second.old_before, second.new_before), (20, 20));
    assert_eq!(second.lines[0].new_number, Some(21));
    assert_eq!(second.lines[2].kind, LineKind::NoNewline);
    assert_eq!((file.additions(), file.deletions()), (3, 1));
}

#[test]
fn files_without_hunks_keep_their_header() {
    let diff = "\
diff --git a/old.png b/new.png
similarity index 100%
rename from old.png
rename to new.png
";

    let [file] = parse(diff).try_into().expect("one file");

    assert!(file.hunks.is_empty());
    assert_eq!(file.status, FileStatus::Renamed);
    assert_eq!(file.before_path(), "old.png");
    assert!(file.header.contains("rename to new.png"));
}

#[test]
fn a_patch_made_without_git_is_read() {
    let diff = "\
Only in new: notes.txt
diff -ru old/src/lib.rs new/src/lib.rs
--- old/src/lib.rs\t2026-12-20 10:00:00.000000000 -0300
+++ new/src/lib.rs\t2026-12-21 10:00:00.000000000 -0300
@@ -1 +1,2 @@
 pub fn one() {}
+pub fn two() {}
--- /dev/null\t1970-01-01 00:00:00.000000000 +0000
+++ new/src/two.rs\t2026-12-21 10:00:00.000000000 -0300
@@ -0,0 +1 @@
+pub struct Two;
";

    let changed = files(diff);

    assert_eq!(changed.len(), 2);
    assert!(changed[0].path.ends_with("src/lib.rs"));
    assert_eq!((changed[0].additions, changed[0].deletions), (1, 0));
    assert_eq!(changed[1].status, FileStatus::Added);
}

#[test]
fn a_hunk_keeps_the_declaration_its_header_names() {
    let diff = "\
diff --git a/src/lib.rs b/src/lib.rs
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -10,2 +10,2 @@ pub fn total() -> u8 {
     let a = 1;
-    a
+    a + 1
";

    let parsed = parse(diff);

    assert_eq!(parsed[0].hunks[0].heading, "pub fn total() -> u8 {");
    assert_eq!(files(&render(&parsed)), files(diff));
    assert_eq!(parse(&render(&parsed)), parsed);
}

#[test]
fn the_signature_of_a_mail_is_not_a_removed_line() {
    let diff = "\
diff --git a/a.txt b/a.txt
--- a/a.txt
+++ b/a.txt
@@ -1 +1 @@
-old
+new
-- \n2.43.0

";

    assert_eq!(files(diff), [change("a.txt", FileStatus::Modified, 1, 1)]);
}
