mod support;

use app::http::handlers::reviews::steps;
use app::models::{ChangeType, LinkDirection, Repository, Review, Step, StepKind, StepLink, SymbolKind};
use laravel::model::create;
use laravel::testing::prelude::*;
use support::GitRepository;

/// A `feature` branch that changes `compute`, removes `helper` while `compute` still calls it, and moves `total`
/// to another file; `report`, which calls `compute`, does not change.
async fn repository_with_feature() -> (GitRepository, Repository) {
    let total = "pub fn total() -> u8 {\n    1 + 2\n}\n";

    let git = GitRepository::new().await;
    git.commit_files(
        "Add the library",
        &[
            (
                "src/lib.rs",
                &format!(
                    "pub fn helper() -> u8 {{\n    1\n}}\n\npub fn compute() -> u8 {{\n    helper() + 1\n}}\n\n\
                     pub fn report() -> String {{\n    compute().to_string()\n}}\n\n{total}"
                ),
            ),
            ("src/money.rs", "pub fn cents() -> u8 {\n    100\n}\n"),
        ],
    )
    .await;
    git.git(&["switch", "--create", "feature"]).await;
    git.commit_files(
        "Change compute, remove helper and move total",
        &[
            (
                "src/lib.rs",
                "pub fn compute() -> u8 {\n    helper() + 2\n}\n\npub fn report() -> String {\n    compute().to_string()\n}\n",
            ),
            ("src/money.rs", &format!("pub fn cents() -> u8 {{\n    100\n}}\n\n{total}")),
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

async fn links_of(step: &Step, direction: LinkDirection) -> laravel::Result<Vec<StepLink>> {
    step.links()
        .filter(StepLink::direction.eq(direction))
        .order_by(StepLink::id)
        .get()
        .await
}

#[laravel::test]
async fn the_analysis_saves_who_calls_each_step_and_whom_it_calls(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_feature().await;
    let review = open_review(&app, &repository).await?;
    let compute = step_named(&review, "compute").await?;
    let helper = step_named(&review, "helper").await?;

    let callers = links_of(&compute, LinkDirection::Caller).await?;

    assert_eq!(callers.len(), 1);
    assert_eq!(callers[0].symbol_name, "report");
    assert_eq!(callers[0].symbol_kind, SymbolKind::Function);
    assert_eq!((callers[0].file_path.as_str(), callers[0].line), ("src/lib.rs", 5));
    assert_eq!(callers[0].linked_step_id, None);

    // `compute` still calls the removed `helper`, whose step it links to...
    let callees = links_of(&compute, LinkDirection::Callee).await?;

    assert_eq!(callees.len(), 1);
    assert_eq!(callees[0].linked_step_id, Some(helper.id));

    let remaining = links_of(&helper, LinkDirection::Caller).await?;

    assert_eq!(helper.change_type, ChangeType::Deleted);
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].linked_step_id, Some(compute.id));

    Ok(())
}

#[laravel::test]
async fn the_analysis_saves_where_a_moved_symbol_was(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_feature().await;
    let review = open_review(&app, &repository).await?;
    let total = step_named(&review, "total").await?;

    assert_eq!(total.kind, StepKind::Moved);
    assert_eq!(total.change_type, ChangeType::Moved);
    assert_eq!(total.file_path, "src/money.rs");
    assert_eq!(total.previous_file_path.as_deref(), Some("src/lib.rs"));
    assert_eq!(total.previous_symbol_name, None);

    Ok(())
}

#[laravel::test]
async fn the_step_page_carries_its_callers_and_callees(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_feature().await;
    let review = open_review(&app, &repository).await?;
    let compute = step_named(&review, "compute").await?;
    let helper = step_named(&review, "helper").await?;

    app.get(&route!(steps::show, (&review, &compute))?)
        .await
        .assert_inertia()
        .component("Steps/Show")
        .has_count("callers", 1)
        .equals("callers.0.symbol_name", "report")
        .equals("callers.0.line", 5)
        .has_count("callees", 1)
        .equals("callees.0.symbol_name", "helper")
        .equals("callees.0.linked_step_id", helper.id);

    app.get(&route!(steps::show, (&review, &helper))?)
        .await
        .assert_inertia()
        .has_count("callers", 1)
        .equals("callers.0.symbol_name", "compute")
        .has_count("callees", 0);

    Ok(())
}
