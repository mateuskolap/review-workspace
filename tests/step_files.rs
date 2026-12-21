mod support;

use app::models::{Repository, Review, Step};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;
use support::GitRepository;

/// A `feature` branch that changes `one` and `two` in the same file, deletes `old.rs`, and moves `total` to
/// another file.
async fn repository_with_feature() -> (GitRepository, Repository) {
    let total = "pub fn total() -> u8 {\n    1 + 2\n}\n";

    let git = GitRepository::new().await;
    git.commit_files(
        "Add the library",
        &[
            (
                "src/lib.rs",
                &format!(
                    "// The library.\n\npub fn one() -> u8 {{\n    1\n}}\n\npub fn keep() -> u8 {{\n    0\n}}\n\n\
                     pub fn two() -> u8 {{\n    2\n}}\n\n{total}"
                ),
            ),
            ("src/old.rs", "pub fn old() -> u8 {\n    9\n}\n"),
            ("src/money.rs", "pub fn cents() -> u8 {\n    100\n}\n"),
        ],
    )
    .await;
    git.git(&["switch", "--create", "feature"]).await;
    git.git(&["rm", "--quiet", "src/old.rs"]).await;
    git.commit_files(
        "Change one and two, delete old and move total",
        &[
            (
                "src/lib.rs",
                "// The library.\n\npub fn one() -> u8 {\n    10\n}\n\npub fn keep() -> u8 {\n    0\n}\n\n\
                 pub fn two() -> u8 {\n    20\n}\n",
            ),
            (
                "src/money.rs",
                &format!("pub fn cents() -> u8 {{\n    100\n}}\n\n{total}"),
            ),
        ],
    )
    .await;

    let repository = create!(Repository {
        name: "project",
        path: git.path(),
        default_branch: "main",
    })
    .await
    .expect("the repository");

    (git, repository)
}

async fn open_review(app: &Application, repository: &Repository) -> laravel::Result<Review> {
    app.post("/reviews")
        .from("/reviews/create")
        .form([
            ("repository_id", repository.id.to_string().as_str()),
            ("base", "main"),
            ("head", "feature"),
        ])
        .await;

    Review::query().first_or_fail().await
}

async fn step_named(review: &Review, name: &str) -> laravel::Result<Step> {
    let round = review.rounds().first_or_fail().await?;

    round.steps().filter(Step::symbol_name.eq(name)).first_or_fail().await
}

/// The step page's `files` prop.
async fn files_of(app: &Application, review: &Review, step: &Step) -> Value {
    let page = app
        .get(format!("/reviews/{}/steps/{}", review.id, step.id))
        .await
        .assert_inertia();

    page.prop("files").cloned().unwrap_or(Value::Null)
}

/// Each line as `kind old new text`, to read a whole file at a glance.
fn lines(file: &Value) -> Vec<String> {
    let number = |value: &Value| value.as_u64().map_or("-".to_owned(), |number| number.to_string());

    file["lines"]
        .as_array()
        .expect("the lines")
        .iter()
        .map(|line| {
            format!(
                "{} {} {} {}",
                line["kind"].as_str().unwrap_or_default(),
                number(&line["old_number"]),
                number(&line["new_number"]),
                line["text"].as_str().unwrap_or_default(),
            )
        })
        .collect()
}

#[laravel::test]
async fn a_step_shows_its_whole_file_with_only_its_own_lines_marked(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_feature().await;
    let review = open_review(&app, &repository).await?;
    let one = step_named(&review, "one").await?;

    let files = files_of(&app, &review, &one).await;

    assert_eq!(files.as_array().map(Vec::len), Some(1));
    assert_eq!(files[0]["path"], "src/lib.rs");
    assert_eq!(
        lines(&files[0]),
        [
            "context 1 1 // The library.",
            "context 2 2 ",
            "context 3 3 pub fn one() -> u8 {",
            "removed 4 -     1",
            "added - 4     10",
            "context 5 5 }",
            "context 6 6 ",
            "context 7 7 pub fn keep() -> u8 {",
            "context 8 8     0",
            "context 9 9 }",
            "context 10 10 ",
            "context 11 11 pub fn two() -> u8 {",
            // `two` and the move of `total` are other steps: their code shows as it is now, without marks...
            "context - 12     20",
            // Git pairs this brace with the one that closed `total`, the old file's last line...
            "context 17 13 }",
        ]
    );

    Ok(())
}

#[laravel::test]
async fn a_deleted_file_shows_every_line_removed(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_feature().await;
    let review = open_review(&app, &repository).await?;
    let old = step_named(&review, "old").await?;

    let files = files_of(&app, &review, &old).await;

    assert_eq!(
        lines(&files[0]),
        ["removed 1 - pub fn old() -> u8 {", "removed 2 -     9", "removed 3 - }"]
    );

    Ok(())
}

#[laravel::test]
async fn a_moved_step_keeps_its_diff_alone(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_feature().await;
    let review = open_review(&app, &repository).await?;
    let total = step_named(&review, "total").await?;

    assert_eq!(files_of(&app, &review, &total).await, Value::Null);

    Ok(())
}
