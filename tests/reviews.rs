mod support;

use app::http::handlers::reviews;
use app::models::{
    AdherenceStatus, AgentRun, ChangeRequest, Conversation, Decision, ExplanationStatus, Message, MessageStatus,
    Repository, Review, ReviewRound, ReviewStatus, RoundStatus, Source, SourceType, Step,
};
use laravel::model::{create, update};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use support::GitRepository;

/// A repository on `main` with a `feature` branch that adds and changes files, registered in the panel.
async fn repository_with_feature() -> (GitRepository, Repository) {
    let git = GitRepository::new().await;
    git.commit_files("Add the library", &[("src/lib.rs", "pub fn one() {}\n")])
        .await;
    git.git(&["switch", "--create", "feature"]).await;
    git.commit_files(
        "Add two",
        &[
            ("src/lib.rs", "pub fn one() {}\n\npub fn two() {}\n"),
            ("src/two.rs", "pub struct Two;\n"),
        ],
    )
    .await;

    let repository = register(&git).await;

    (git, repository)
}

async fn register(git: &GitRepository) -> Repository {
    create!(Repository {
        name: "project",
        path: git.path(),
        default_branch: "main",
    })
    .await
    .expect("the repository")
}

async fn open_review(app: &Application, repository: &Repository, base: &str, head: &str) -> TestResponse {
    app.post("/reviews")
        .from("/reviews")
        .form([
            ("repository_id", repository.id.to_string().as_str()),
            ("base", base),
            ("head", head),
        ])
        .await
}

#[laravel::test]
async fn opening_a_review_snapshots_the_branch_since_it_left_the_base(app: Application) -> laravel::Result<()> {
    let (git, repository) = repository_with_feature().await;
    let merge_base = git.rev_parse("main").await;
    let tip = git.rev_parse("feature").await;

    // The base moves on after the branch left it; that change is not part of the review...
    git.git(&["switch", "main"]).await;
    git.commit_files("Change main", &[("README.md", "Main only\n")]).await;

    let response = open_review(&app, &repository, "main", "feature").await;

    let review = Review::query().first_or_fail().await?;
    response.assert_redirect_to_route(reviews::show, &review);

    assert_eq!(review.repository_id, repository.id);
    assert_eq!(review.source_type, SourceType::Branches);
    assert_eq!(
        review.source,
        Source::Branches {
            base: "main".to_owned(),
            head: "feature".to_owned(),
        }
    );
    assert_eq!(review.status, ReviewStatus::Open);

    let round = review.rounds().first_or_fail().await?;

    assert_eq!(round.number, 1);
    assert_eq!(round.status, RoundStatus::InReview);
    assert_eq!(round.base_ref.as_deref(), Some(merge_base.as_str()));
    assert_eq!(round.head_ref.as_deref(), Some(tip.as_str()));
    assert!(round.diff_snapshot.contains("diff --git a/src/lib.rs b/src/lib.rs"));
    assert!(round.diff_snapshot.contains("+pub fn two() {}"));
    assert!(round.diff_snapshot.contains("diff --git a/src/two.rs b/src/two.rs"));
    assert!(!round.diff_snapshot.contains("README.md"));
    assert!(round.uncommitted_files.is_empty());

    Ok(())
}

#[laravel::test]
async fn new_commits_on_the_branch_leave_the_review_unchanged(app: Application) -> laravel::Result<()> {
    let (git, repository) = repository_with_feature().await;
    let tip = git.rev_parse("feature").await;

    open_review(&app, &repository, "main", "feature").await;
    let snapshot = ReviewRound::query().first_or_fail().await?;

    git.commit_files("Add three", &[("src/three.rs", "pub struct Three;\n")])
        .await;

    let review = Review::query().first_or_fail().await?;
    let round = ReviewRound::query().first_or_fail().await?;

    assert_eq!(round.head_ref.as_deref(), Some(tip.as_str()));
    assert_eq!(round.diff_snapshot, snapshot.diff_snapshot);
    assert!(!round.diff_snapshot.contains("three.rs"));

    app.get(&route!(reviews::show, &review)?)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("files", 2);

    Ok(())
}

#[laravel::test]
async fn uncommitted_changes_are_listed_and_left_out_of_the_diff(app: Application) -> laravel::Result<()> {
    let (git, repository) = repository_with_feature().await;
    git.write(
        "src/lib.rs",
        "pub fn one() {}\n\npub fn two() {}\n\npub fn draft() {}\n",
    );
    git.write("notes/todo.md", "Draft\n");
    git.write("src/staged.rs", "pub struct Staged;\n");
    git.git(&["add", "src/staged.rs"]).await;

    open_review(&app, &repository, "main", "feature").await;

    let round = ReviewRound::query().first_or_fail().await?;

    assert_eq!(
        *round.uncommitted_files,
        ["notes/todo.md", "src/lib.rs", "src/staged.rs"]
    );
    assert!(!round.diff_snapshot.contains("draft"));
    assert!(!round.diff_snapshot.contains("staged.rs"));
    assert!(!round.diff_snapshot.contains("todo.md"));

    Ok(())
}

#[laravel::test]
async fn ignored_files_are_not_uncommitted_changes(app: Application) -> laravel::Result<()> {
    let (git, repository) = repository_with_feature().await;
    git.commit_files("Ignore the build", &[(".gitignore", "target/\n")])
        .await;
    git.write("target/debug/app", "binary");

    open_review(&app, &repository, "main", "feature").await;

    let round = ReviewRound::query().first_or_fail().await?;
    assert!(round.uncommitted_files.is_empty());

    Ok(())
}

#[laravel::test]
async fn remote_tracking_branches_can_be_reviewed(app: Application) -> laravel::Result<()> {
    let (origin, _) = repository_with_feature().await;
    let clone = GitRepository::clone_of(&origin, "app").await;
    let repository = register(&clone).await;

    open_review(&app, &repository, "origin/main", "origin/feature").await;

    let round = ReviewRound::query().first_or_fail().await?;
    assert_eq!(round.head_ref, Some(origin.rev_parse("feature").await));

    Ok(())
}

#[laravel::test]
async fn branches_that_cannot_be_compared_are_rejected(app: Application) -> laravel::Result<()> {
    let (git, repository) = repository_with_feature().await;
    git.git(&["branch", "same-as-main", "main"]).await;
    git.git(&["branch", "behind-main", "main~1"]).await;
    git.git(&["switch", "--orphan", "unrelated"]).await;
    git.commit_files("Start over", &[("other.txt", "Other\n")]).await;
    git.git(&["switch", "feature"]).await;
    git.git(&["switch", "--create", "empty-commits", "main"]).await;
    git.commit("Nothing").await;

    let cases = [
        ("main", "", "head", "Escolha a branch de origem."),
        ("", "feature", "base", "Escolha a branch base."),
        (
            "main",
            "main",
            "head",
            "Escolha uma branch de origem diferente da base.",
        ),
        (
            "main",
            "same-as-main",
            "head",
            "A branch same-as-main não tem alterações em relação a main.",
        ),
        (
            "main",
            "behind-main",
            "head",
            "A branch behind-main não tem alterações em relação a main.",
        ),
        (
            "main",
            "empty-commits",
            "head",
            "A branch empty-commits não tem alterações em relação a main.",
        ),
        (
            "main",
            "unrelated",
            "head",
            "As branches unrelated e main não têm histórico em comum.",
        ),
        (
            "main",
            "missing",
            "head",
            "A branch missing não existe neste repositório.",
        ),
        (
            "missing",
            "feature",
            "base",
            "A branch missing não existe neste repositório.",
        ),
    ];

    for (base, head, field, message) in cases {
        open_review(&app, &repository, base, head)
            .await
            .assert_redirect_back_with_errors(&[field])
            .assert_invalid_messages(&[(field, message)]);
    }

    app.assert_database_empty("reviews").await;
    app.assert_database_empty("review_rounds").await;

    Ok(())
}

#[laravel::test]
async fn a_branch_already_under_review_against_the_same_base_is_rejected(app: Application) -> laravel::Result<()> {
    let (git, repository) = repository_with_feature().await;
    git.git(&["branch", "other", "feature"]).await;
    git.git(&["switch", "--create", "other-base", "main"]).await;
    git.commit_files("Diverge", &[("README.md", "Other base\n")]).await;

    open_review(&app, &repository, "main", "feature").await;

    open_review(&app, &repository, "main", "feature")
        .await
        .assert_redirect_back_with_errors(&["head"])
        .assert_invalid_messages(&[(
            "head",
            "Já existe uma revisão de feature em relação a main neste repositório.",
        )]);

    assert_eq!(Review::query().count().await?, 1);
    assert_eq!(ReviewRound::query().count().await?, 1);

    // Another head or another base is a different review...
    open_review(&app, &repository, "main", "other").await;
    open_review(&app, &repository, "other-base", "feature").await;

    assert_eq!(Review::query().count().await?, 3);

    Ok(())
}

#[laravel::test]
async fn a_repository_whose_folder_is_gone_is_rejected(app: Application) {
    let repository = Repository::factory().create().await.unwrap();

    open_review(&app, &repository, "main", "feature")
        .await
        .assert_redirect_back_with_errors(&["repository_id"])
        .assert_invalid_messages(&[(
            "repository_id",
            &format!(
                "Não foi possível ler o repositório em {}. Confira se a pasta ainda existe.",
                repository.path
            ),
        )]);

    app.assert_database_empty("reviews").await;
}

#[laravel::test]
async fn a_review_needs_a_registered_repository(app: Application) {
    for (repository_id, message) in [
        ("", "Escolha um repositório."),
        ("999999", "Este repositório não está cadastrado."),
    ] {
        app.post("/reviews")
            .from("/reviews")
            .form([("repository_id", repository_id), ("base", "main"), ("head", "feature")])
            .await
            .assert_redirect_back_with_errors(&["repository_id"])
            .assert_invalid_messages(&[("repository_id", message)]);
    }
}

#[laravel::test]
async fn the_review_page_shows_the_round_and_its_files(app: Application) -> laravel::Result<()> {
    let (git, repository) = repository_with_feature().await;
    git.write("scratch.txt", "Not committed\n");

    open_review(&app, &repository, "main", "feature").await;
    let review = Review::query().first_or_fail().await?;

    app.get(&route!(reviews::show, &review)?)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Reviews/Show")
        .equals("review.source.head", "feature")
        .equals("review.repository.name", "project")
        .equals("round.number", 1)
        .equals("round.uncommitted_files", json!(["scratch.txt"]))
        .missing("round.diff_snapshot")
        .equals(
            "files",
            json!([
                {
                    "path": "src/lib.rs",
                    "old_path": null,
                    "status": "modified",
                    "additions": 2,
                    "deletions": 0,
                    "binary": false,
                },
                {
                    "path": "src/two.rs",
                    "old_path": null,
                    "status": "added",
                    "additions": 1,
                    "deletions": 0,
                    "binary": false,
                },
            ]),
        );

    Ok(())
}

#[laravel::test]
async fn the_reviews_page_lists_reviews_by_status(app: Application) -> laravel::Result<()> {
    let older = Review::factory().create().await?;
    let newer = Review::factory().create().await?;
    let completed = Review::factory()
        .state(|review, _| review.status(ReviewStatus::Completed))
        .create()
        .await?;

    app.get("/reviews")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Reviews/Index")
        .equals("filter", "open")
        .equals("open", 2)
        .equals("completed", 1)
        .has_count("reviews", 2)
        .equals("reviews.0.id", newer.id)
        .equals("reviews.1.id", older.id)
        .has("reviews.0.repository.name")
        .equals("reviews.0.rounds_count", 0);

    app.get("/reviews?status=completed")
        .await
        .assert_inertia()
        .equals("filter", "completed")
        .has_count("reviews", 1)
        .equals("reviews.0.id", completed.id);

    Ok(())
}

#[laravel::test]
async fn the_reviews_page_shows_the_progress_of_the_latest_round(app: Application) -> laravel::Result<()> {
    let review = Review::factory().create().await?;
    let first = ReviewRound::factory()
        .for_(ReviewRound::review, &review)
        .create()
        .await?;
    let latest = ReviewRound::factory()
        .for_(ReviewRound::review, &review)
        .state(|round, _| round.number(2u32))
        .create()
        .await?;

    Step::factory()
        .for_(Step::round, &first)
        .state(|step, _| step.decision(Decision::Approved))
        .create()
        .await?;

    for (position, decision) in [(1u32, Decision::Approved), (2, Decision::Doubt), (3, Decision::Pending)] {
        Step::factory()
            .for_(Step::round, &latest)
            .state(move |step, _| step.position(position).decision(decision))
            .create()
            .await?;
    }

    let analyzing = ReviewRound::factory()
        .state(|round, _| round.status(RoundStatus::Analyzing))
        .create()
        .await?;

    app.get("/reviews")
        .await
        .assert_ok()
        .assert_inertia()
        .equals(&format!("progress.{}.status", review.id), "in_review")
        .equals(&format!("progress.{}.decided", review.id), 2)
        .equals(&format!("progress.{}.steps", review.id), 3)
        .equals(&format!("progress.{}.status", analyzing.review_id), "analyzing")
        .equals(&format!("progress.{}.steps", analyzing.review_id), 0);

    Ok(())
}

#[laravel::test]
async fn deleting_a_review_deletes_everything_made_in_it(app: Application) -> laravel::Result<()> {
    let round = ReviewRound::factory().create().await?;
    let review = Review::find_or_fail(round.review_id).await?;
    let repository = Repository::find_or_fail(review.repository_id).await?;
    let step = Step::factory().for_(Step::round, &round).create().await?;
    let request = ChangeRequest::factory()
        .for_(ChangeRequest::step, &step)
        .create()
        .await?;
    let conversation = Conversation::factory()
        .for_(Conversation::review, &review)
        .create()
        .await?;
    let message = Message::factory()
        .for_(Message::conversation, &conversation)
        .create()
        .await?;
    let run = AgentRun::factory().for_(AgentRun::review, &review).create().await?;
    let other = ReviewRound::factory().create().await?;

    app.delete(format!("/reviews/{}", review.id))
        .await
        .assert_redirect_to_route(reviews::index, ());

    app.assert_model_missing(&review).await;
    app.assert_model_missing(&round).await;
    app.assert_model_missing(&step).await;
    app.assert_model_missing(&request).await;
    app.assert_model_missing(&conversation).await;
    app.assert_model_missing(&message).await;
    app.assert_model_missing(&run).await;
    app.assert_model_exists(&repository).await;
    app.assert_model_exists(&other).await;

    Ok(())
}

#[laravel::test]
async fn deleting_a_completed_review_goes_back_to_the_completed_ones(app: Application) -> laravel::Result<()> {
    let review = Review::factory()
        .state(|review, _| review.status(ReviewStatus::Completed))
        .create()
        .await?;

    app.delete(format!("/reviews/{}", review.id))
        .await
        .assert_redirect_to("/reviews?status=completed");

    app.assert_model_missing(&review).await;

    Ok(())
}

#[laravel::test]
async fn a_review_is_not_deleted_while_something_works_on_it(app: Application) -> laravel::Result<()> {
    let analyzing = ReviewRound::factory()
        .state(|round, _| round.status(RoundStatus::Analyzing))
        .create()
        .await?;
    let comparing = ReviewRound::factory()
        .state(|round, _| round.adherence_status(AdherenceStatus::Generating))
        .create()
        .await?;
    let explaining = ReviewRound::factory().create().await?;
    Step::factory()
        .for_(Step::round, &explaining)
        .state(|step, _| step.explanation_status(ExplanationStatus::Generating))
        .create()
        .await?;
    let conversation = Conversation::factory().create().await?;
    let mut answer = Message::factory()
        .for_(Message::conversation, &conversation)
        .state(|message, _| message.status(MessageStatus::Generating))
        .create()
        .await?;

    for review_id in [analyzing.review_id, conversation.review_id] {
        app.delete(format!("/reviews/{review_id}"))
            .from("/reviews")
            .await
            .assert_redirect_back_with_errors(&["review"]);

        app.assert_model_exists(&Review::find_or_fail(review_id).await?).await;
    }

    update!(answer {
        status: MessageStatus::Ready
    })
    .await?;

    // What the AI does on its own as a review opens takes long, so that doesn't hold the review...
    for review_id in [conversation.review_id, comparing.review_id, explaining.review_id] {
        app.delete(format!("/reviews/{review_id}"))
            .await
            .assert_redirect_to_route(reviews::index, ());
    }

    Ok(())
}
