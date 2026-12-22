mod support;

use app::actions;
use app::http::handlers::reviews;
use app::jobs::AnalyzeRound;
use app::models::{AdherenceStatus, Repository, Review, ReviewRound, RoundStatus, Step, StepKind, SymbolKind};
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;
use support::GitRepository;

/// A repository on `main` with a `feature` branch that changes one function, adds another, and bumps a lockfile.
async fn repository_with_feature() -> (GitRepository, Repository) {
    let git = GitRepository::new().await;
    git.commit_files(
        "Add the library",
        &[
            ("src/lib.rs", "pub fn one() -> u8 {\n    1\n}\n"),
            ("Cargo.lock", "version = 1\n"),
        ],
    )
    .await;
    git.git(&["switch", "--create", "feature"]).await;
    git.commit_files(
        "Change one and add two",
        &[
            (
                "src/lib.rs",
                "pub fn one() -> u8 {\n    10\n}\n\npub fn two() -> u8 {\n    2\n}\n",
            ),
            ("Cargo.lock", "version = 2\n"),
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
        .from("/reviews")
        .form([
            ("repository_id", repository.id.to_string().as_str()),
            ("base", "main"),
            ("head", "feature"),
        ])
        .await;

    Review::query().first_or_fail().await
}

#[laravel::test]
async fn a_review_is_explained_with_the_picked_model(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_feature().await;
    let queue = queue::fake();
    let open_with = |model: &'static str| {
        app.post("/reviews").from("/reviews").form([
            ("repository_id", repository.id.to_string().as_str()),
            ("base", "main"),
            ("head", "feature"),
            ("model", model),
        ])
    };

    open_with("gpt-4").await.assert_redirect_back_with_errors(&["model"]);
    queue.assert_nothing_pushed();

    open_with("haiku").await;
    queue.assert_pushed_where::<AnalyzeRound>(|job| job.model == "haiku");

    Ok(())
}

#[laravel::test]
async fn opening_a_review_queues_the_analysis_of_its_first_round(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_feature().await;
    let queue = queue::fake();

    let review = open_review(&app, &repository).await?;
    let round = review.rounds().first_or_fail().await?;

    assert_eq!(round.status, RoundStatus::Analyzing);
    queue.assert_pushed_where::<AnalyzeRound>(|job| job.round.id == round.id && job.model == "sonnet");

    app.get(&route!(reviews::show, &review)?)
        .await
        .assert_inertia()
        .equals("round.status", "analyzing")
        .has_count("steps", 0);

    Ok(())
}

#[laravel::test]
async fn the_analysis_saves_the_script_in_order_and_opens_the_round(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_feature().await;
    let queue = queue::fake();
    let review = open_review(&app, &repository).await?;
    let round = review.rounds().first_or_fail().await?;

    app.job(AnalyzeRound {
        round: round.clone(),
        model: "sonnet".to_owned(),
    })
    .await
    .assert_succeeded();

    let steps = round.steps().order_by(Step::position).get().await?;
    let script: Vec<_> = steps
        .iter()
        .map(|step| {
            (
                step.position,
                step.kind,
                step.file_path.as_str(),
                step.symbol_name.as_deref(),
            )
        })
        .collect();

    assert_eq!(
        script,
        [
            (1, StepKind::Generated, "Cargo.lock", None),
            (2, StepKind::Symbol, "src/lib.rs", Some("one")),
            (3, StepKind::Symbol, "src/lib.rs", Some("two")),
        ]
    );
    assert_eq!(steps[1].symbol_kind, Some(SymbolKind::Function));
    assert_eq!(steps[1].language.as_deref(), Some("rust"));
    assert_eq!(
        steps[1].diff,
        "@@ -1,3 +1,3 @@\n pub fn one() -> u8 {\n-    1\n+    10\n }\n"
    );
    assert_eq!(steps[1].lines_changed, 2);

    assert_eq!(ReviewRound::find_or_fail(round.id).await?.status, RoundStatus::InReview);

    queue.assert_pushed::<AnalyzeRound>();

    app.get(&route!(reviews::show, &review)?)
        .await
        .assert_inertia()
        .equals("round.status", "in_review")
        .has_count("steps", 3);

    Ok(())
}

#[laravel::test]
async fn analyzing_a_round_again_replaces_its_steps(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_feature().await;
    let queue = queue::fake();
    let review = open_review(&app, &repository).await?;
    let round = review.rounds().first_or_fail().await?;

    app.job(AnalyzeRound {
        round: round.clone(),
        model: "sonnet".to_owned(),
    })
    .await
    .assert_succeeded();
    app.job(AnalyzeRound {
        round: round.clone(),
        model: "sonnet".to_owned(),
    })
    .await
    .assert_succeeded();

    assert_eq!(round.steps().count().await?, 3);
    queue.assert_pushed_times::<AnalyzeRound>(1);

    Ok(())
}

#[laravel::test]
async fn without_a_queue_worker_the_review_is_ready_as_soon_as_it_opens(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_feature().await;

    let review = open_review(&app, &repository).await?;
    let round = review.rounds().first_or_fail().await?;

    assert_eq!(round.status, RoundStatus::InReview);
    assert_eq!(round.steps().count().await?, 3);

    Ok(())
}

#[laravel::test]
async fn a_repository_that_cannot_be_read_fails_the_analysis(app: Application) -> laravel::Result<()> {
    let (git, repository) = repository_with_feature().await;
    let _queue = queue::fake();
    let review = open_review(&app, &repository).await?;
    let round = review.rounds().first_or_fail().await?;

    std::fs::remove_dir_all(git.root()).expect("the repository's folder");

    app.job(AnalyzeRound {
        round: round.clone(),
        model: "sonnet".to_owned(),
    })
    .await
    .assert_failed();
    assert_eq!(round.steps().count().await?, 0);

    // What the queue does once the job has given up...
    let mut round = round;
    update!(round {
        adherence_status: AdherenceStatus::Generating
    })
    .await?;
    actions::rounds::fail_analysis(round.clone()).await?;

    let round = ReviewRound::find_or_fail(round.id).await?;
    assert_eq!(round.status, RoundStatus::Failed);
    assert_eq!(round.adherence_status, None);

    app.get(&route!(reviews::show, &review)?)
        .await
        .assert_inertia()
        .equals("round.status", "failed");

    Ok(())
}
