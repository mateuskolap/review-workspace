mod support;

use app::analysis::{StepDraft, analyze};
use app::git::{CommitFiles, Snapshot};
use app::models::{ChangeType, StepKind, SymbolKind};
use laravel::testing::prelude::*;
use support::GitRepository;

/// Commits `before` on `main` and `after` on `feature`, then analyzes the change between them.
async fn change(before: &[(&str, &str)], after: &[(&str, &str)]) -> Vec<StepDraft> {
    let git = GitRepository::new().await;
    git.commit_files("Before", before).await;
    git.git(&["switch", "--create", "feature"]).await;
    git.commit_files("After", after).await;

    analyze_feature(&git).await
}

async fn analyze_feature(git: &GitRepository) -> Vec<StepDraft> {
    let snapshot = Snapshot::take(git.root(), "main", "feature").await.expect("a snapshot");
    let files = CommitFiles::open(git.root(), &snapshot.base_ref, &snapshot.head_ref).expect("the commits");

    analyze(&snapshot.diff, &files)
}

/// The steps as (name or path, kind, change) to compare a whole script at a glance.
fn outline(steps: &[StepDraft]) -> Vec<(String, Option<SymbolKind>, ChangeType)> {
    steps
        .iter()
        .map(|step| {
            let name = step.symbol_name.clone().unwrap_or_else(|| step.file_path.clone());

            (name, step.symbol_kind, step.change_type)
        })
        .collect()
}

fn entry(name: &str, kind: Option<SymbolKind>, change: ChangeType) -> (String, Option<SymbolKind>, ChangeType) {
    (name.to_owned(), kind, change)
}

const LIBRARY: &str = "\
pub fn kept() -> u8 {
    1
}

pub fn changed() -> u8 {
    2
}

pub fn removed() -> u8 {
    3
}

pub fn untouched() -> u8 {
    4
}
";

const LIBRARY_AFTER: &str = "\
pub fn kept() -> u8 {
    1
}

pub fn changed() -> u8 {
    20
}

pub fn untouched() -> u8 {
    4
}

pub fn added() -> u8 {
    5
}
";

#[laravel::test]
async fn added_changed_and_removed_functions_each_get_a_step(_app: Application) {
    let steps = change(&[("src/lib.rs", LIBRARY)], &[("src/lib.rs", LIBRARY_AFTER)]).await;

    assert_eq!(
        outline(&steps),
        [
            entry("changed", Some(SymbolKind::Function), ChangeType::Modified),
            entry("removed", Some(SymbolKind::Function), ChangeType::Deleted),
            entry("added", Some(SymbolKind::Function), ChangeType::Added),
        ]
    );
    assert!(steps.iter().all(|step| step.kind == StepKind::Symbol));
    assert!(steps.iter().all(|step| step.language == Some("rust")));
}

#[laravel::test]
async fn a_step_carries_only_the_diff_of_its_symbol(_app: Application) {
    let steps = change(&[("src/lib.rs", LIBRARY)], &[("src/lib.rs", LIBRARY_AFTER)]).await;

    // The context lines that belong to neighboring symbols are left out...
    assert_eq!(
        steps[0].diff,
        "@@ -5,3 +5,3 @@\n pub fn changed() -> u8 {\n-    2\n+    20\n }\n"
    );
    assert_eq!(steps[0].lines_changed, 2);

    assert_eq!(
        steps[1].diff,
        "@@ -9,3 +5,0 @@\n-pub fn removed() -> u8 {\n-    3\n-}\n"
    );
    assert_eq!(steps[1].lines_changed, 3);
}

const SHAPES: &str = "\
use std::fmt;

/// A point on the plane.
#[derive(Debug)]
pub struct Point {
    pub x: i32,
}

pub enum Shape {
    Dot,
}

pub trait Area {
    fn area(&self) -> i32;

    fn double(&self) -> i32 {
        self.area() * 2
    }
}

impl Point {
    pub fn new(x: i32) -> Self {
        Self { x }
    }
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, \"{}\", self.x)
    }
}

mod helpers {
    pub fn helper() -> i32 {
        1
    }
}
";

#[laravel::test]
async fn every_kind_of_symbol_is_named_and_classified(_app: Application) {
    let steps = change(&[("src/lib.rs", "")], &[("src/lib.rs", SHAPES)]).await;

    assert_eq!(
        outline(&steps),
        [
            entry("src/lib.rs", None, ChangeType::Modified),
            entry("Point", Some(SymbolKind::Struct), ChangeType::Added),
            entry("Shape", Some(SymbolKind::Enum), ChangeType::Added),
            entry("Area", Some(SymbolKind::Trait), ChangeType::Added),
            entry("Area::double", Some(SymbolKind::Method), ChangeType::Added),
            entry("Point::new", Some(SymbolKind::Method), ChangeType::Added),
            entry(
                "<Point as fmt::Display>::fmt",
                Some(SymbolKind::Method),
                ChangeType::Added
            ),
            entry("helpers::helper", Some(SymbolKind::Function), ChangeType::Added),
        ]
    );
}

#[laravel::test]
async fn attributes_and_doc_comments_belong_to_the_symbol_below_them(_app: Application) {
    let steps = change(&[("src/lib.rs", "")], &[("src/lib.rs", SHAPES)]).await;
    let point = steps
        .iter()
        .find(|step| step.symbol_name.as_deref() == Some("Point"))
        .expect("the struct");

    assert_eq!(
        point.diff,
        "@@ -0,0 +3,5 @@\n+/// A point on the plane.\n+#[derive(Debug)]\n+pub struct Point {\n+    pub x: i32,\n+}\n"
    );
}

#[laravel::test]
async fn changes_outside_any_symbol_become_a_block_step_before_the_symbols_below(_app: Application) {
    let before = "use std::fmt;\n\npub const LIMIT: u8 = 1;\n\npub fn run() -> u8 {\n    LIMIT\n}\n";
    let after = "use std::fmt;\nuse std::io;\n\npub const LIMIT: u8 = 2;\n\npub fn run() -> u8 {\n    LIMIT + 1\n}\n";

    let steps = change(&[("src/lib.rs", before)], &[("src/lib.rs", after)]).await;

    assert_eq!(
        outline(&steps),
        [
            entry("src/lib.rs", None, ChangeType::Modified),
            entry("run", Some(SymbolKind::Function), ChangeType::Modified),
        ]
    );
    assert_eq!(steps[0].kind, StepKind::Hunk);
    assert_eq!(
        steps[0].diff,
        "@@ -1,4 +1,5 @@\n use std::fmt;\n+use std::io;\n \n-pub const LIMIT: u8 = 1;\n+pub const LIMIT: u8 = 2;\n \n"
    );
}

#[laravel::test]
async fn blocks_apart_from_each_other_are_separate_steps(_app: Application) {
    let filler: String = (0..12)
        .map(|number| format!("pub const FILLER_{number}: u8 = 0;\n"))
        .collect();
    let before = format!("pub const FIRST: u8 = 1;\n{filler}pub const LAST: u8 = 1;\n");
    let after = format!("pub const FIRST: u8 = 2;\n{filler}pub const LAST: u8 = 2;\n");

    let steps = change(&[("src/lib.rs", &before)], &[("src/lib.rs", &after)]).await;

    assert_eq!(steps.len(), 2);
    assert!(steps.iter().all(|step| step.kind == StepKind::Hunk));
    assert!(steps[0].diff.contains("FIRST"));
    assert!(steps[1].diff.contains("LAST"));
}

#[laravel::test]
async fn a_new_impl_is_only_the_wrapper_of_its_methods(_app: Application) {
    let before = "pub struct Counter;\n";
    let after = "pub struct Counter;\n\nimpl Counter {\n    pub fn new() -> Self {\n        Self\n    }\n\n    pub fn reset(&mut self) {}\n}\n";

    let steps = change(&[("src/lib.rs", before)], &[("src/lib.rs", after)]).await;

    assert_eq!(
        outline(&steps),
        [
            entry("Counter::new", Some(SymbolKind::Method), ChangeType::Added),
            entry("Counter::reset", Some(SymbolKind::Method), ChangeType::Added),
        ]
    );
}

#[laravel::test]
async fn a_new_impl_without_methods_still_gets_a_step(_app: Application) {
    let steps = change(
        &[("src/lib.rs", "pub struct Marker;\n")],
        &[("src/lib.rs", "pub struct Marker;\n\nimpl Marker {}\n")],
    )
    .await;

    assert_eq!(
        outline(&steps),
        [entry("impl Marker", Some(SymbolKind::Impl), ChangeType::Added)]
    );
}

#[laravel::test]
async fn changing_what_an_impl_declares_outside_its_methods_is_a_step_of_the_impl(_app: Application) {
    let before = "pub struct Counter;\n\nimpl Counter {\n    pub const START: u8 = 0;\n\n    pub fn new() -> Self {\n        Self\n    }\n}\n";
    let after = "pub struct Counter;\n\nimpl Counter {\n    pub const START: u8 = 1;\n\n    pub fn new() -> Self {\n        Self\n    }\n}\n";

    let steps = change(&[("src/lib.rs", before)], &[("src/lib.rs", after)]).await;

    assert_eq!(
        outline(&steps),
        [entry("impl Counter", Some(SymbolKind::Impl), ChangeType::Modified)]
    );
    assert_eq!(
        steps[0].diff,
        "@@ -3,3 +3,3 @@\n impl Counter {\n-    pub const START: u8 = 0;\n+    pub const START: u8 = 1;\n \n"
    );
}

#[laravel::test]
async fn languages_not_analyzed_yet_become_block_steps_per_hunk(_app: Application) {
    let before: String = (1..=30).map(|number| format!("line {number}\n")).collect();
    let after = before
        .replace("line 2\n", "line two\n")
        .replace("line 28\n", "line twenty-eight\n");

    let steps = change(&[("docs/notes.md", &before)], &[("docs/notes.md", &after)]).await;

    assert_eq!(steps.len(), 2);
    assert!(
        steps
            .iter()
            .all(|step| step.kind == StepKind::Hunk && step.language.is_none())
    );
    assert!(steps.iter().all(|step| step.file_path == "docs/notes.md"));
    assert_eq!(
        steps[0].diff,
        "@@ -1,5 +1,5 @@\n line 1\n-line 2\n+line two\n line 3\n line 4\n line 5\n"
    );
    assert_eq!(steps[1].lines_changed, 2);
}

#[laravel::test]
async fn lockfiles_and_marked_files_are_generated_steps(_app: Application) {
    let steps = change(
        &[
            (
                ".gitattributes",
                "*.snap linguist-generated\ndocs/api.md -linguist-generated\n",
            ),
            ("Cargo.lock", "version = 1\n"),
            ("public/build/app.js", "one\n"),
            ("tests/a.snap", "one\n"),
            ("docs/api.md", "one\n"),
            ("docs/other.md", "one\n"),
        ],
        &[
            ("Cargo.lock", "version = 2\n"),
            ("public/build/app.js", "two\n"),
            ("tests/a.snap", "two\n"),
            ("docs/api.md", "two\n"),
            ("docs/other.md", "two\n"),
        ],
    )
    .await;

    let kinds: Vec<_> = steps.iter().map(|step| (step.file_path.as_str(), step.kind)).collect();

    assert_eq!(
        kinds,
        [
            ("Cargo.lock", StepKind::Generated),
            ("docs/api.md", StepKind::Hunk),
            ("docs/other.md", StepKind::Hunk),
            ("public/build/app.js", StepKind::Generated),
            ("tests/a.snap", StepKind::Generated),
        ]
    );
    assert_eq!(steps[0].diff, "@@ -1 +1 @@\n-version = 1\n+version = 2\n");
    assert_eq!(steps[0].lines_changed, 2);
}

#[laravel::test]
async fn deleted_and_renamed_files_are_analyzed_by_their_own_versions(_app: Application) {
    let git = GitRepository::new().await;
    git.commit_files(
        "Before",
        &[
            ("src/gone.rs", "pub fn gone() {}\n"),
            (
                "src/old.rs",
                "pub fn kept() -> u8 {\n    1\n}\n\npub fn tweaked() -> u8 {\n    2\n}\n",
            ),
            ("src/moved.rs", "pub fn same() {}\n"),
        ],
    )
    .await;
    git.git(&["switch", "--create", "feature"]).await;
    git.git(&["rm", "--quiet", "src/gone.rs"]).await;
    git.git(&["mv", "src/old.rs", "src/new.rs"]).await;
    git.git(&["mv", "src/moved.rs", "src/elsewhere.rs"]).await;
    git.write(
        "src/new.rs",
        "pub fn kept() -> u8 {\n    1\n}\n\npub fn tweaked() -> u8 {\n    3\n}\n",
    );
    git.git(&["add", "--all"]).await;
    git.git(&["commit", "--message", "Reshuffle"]).await;

    let steps = analyze_feature(&git).await;

    let described: Vec<_> = steps
        .iter()
        .map(|step| (step.file_path.as_str(), step.symbol_name.as_deref(), step.change_type))
        .collect();

    assert_eq!(
        described,
        [
            ("src/elsewhere.rs", None, ChangeType::Renamed),
            ("src/gone.rs", Some("gone"), ChangeType::Deleted),
            ("src/new.rs", Some("tweaked"), ChangeType::Modified),
        ]
    );
}

#[laravel::test]
async fn binary_files_get_a_step_without_lines(_app: Application) {
    let steps = change(&[("README.md", "hello\n")], &[("logo.png", "\u{0}\u{1}binary\u{0}")]).await;

    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].kind, StepKind::Hunk);
    assert_eq!(steps[0].file_path, "logo.png");
    assert_eq!(steps[0].lines_changed, 0);
    assert!(steps[0].diff.contains("Binary files"));
}

#[laravel::test]
async fn a_file_with_only_blank_line_changes_is_not_dropped(_app: Application) {
    let steps = change(
        &[("src/lib.rs", "pub fn one() {}\n\npub fn two() {}\n")],
        &[("src/lib.rs", "pub fn one() {}\n\n\npub fn two() {}\n")],
    )
    .await;

    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].kind, StepKind::Hunk);
    assert_eq!(steps[0].lines_changed, 1);
}

#[laravel::test]
async fn code_that_does_not_parse_is_still_analyzed_as_far_as_possible(_app: Application) {
    let before = "pub fn fine() -> u8 {\n    1\n}\n\npub fn broken( {\n    2\n";
    let after = "pub fn fine() -> u8 {\n    10\n}\n\npub fn broken( {\n    2\n";

    let steps = change(&[("src/lib.rs", before)], &[("src/lib.rs", after)]).await;

    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].symbol_name.as_deref(), Some("fine"));
}

#[laravel::test]
async fn the_missing_newline_marker_stays_with_its_line(_app: Application) {
    let steps = change(
        &[("src/lib.rs", "pub fn one() {}\n\npub fn two() -> u8 { 2 }")],
        &[("src/lib.rs", "pub fn one() {}\n\npub fn two() -> u8 { 3 }")],
    )
    .await;

    assert_eq!(steps.len(), 1);
    assert_eq!(
        steps[0].diff,
        "@@ -3 +3 @@\n-pub fn two() -> u8 { 2 }\n\\ No newline at end of file\n+pub fn two() -> u8 { 3 }\n\\ No newline at end of file\n"
    );
}
