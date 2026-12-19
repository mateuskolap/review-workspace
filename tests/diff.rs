use app::git::diff::{FileChange, FileStatus, files};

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
