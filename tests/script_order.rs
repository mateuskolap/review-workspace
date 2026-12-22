mod support;

use app::analysis::{StepDraft, analyze};
use app::git::{CommitFiles, Snapshot};
use app::http::handlers::reviews::steps;
use app::models::{Repository, Review, Step, StepKind};
use laravel::db::{self, col};
use laravel::model::create;
use laravel::testing::prelude::*;
use support::GitRepository;

/// Commits `before` on `main` and `after` on `feature`, then analyzes the change between them.
async fn change(before: &[(&str, &str)], after: &[(&str, &str)]) -> Vec<StepDraft> {
    let git = GitRepository::new().await;
    git.commit_files("Before", before).await;
    git.git(&["switch", "--create", "feature"]).await;
    git.commit_files("After", after).await;

    let snapshot = Snapshot::take(git.root(), "main", "feature").await.expect("a snapshot");
    let files = CommitFiles::open(git.root(), &snapshot.base_ref, &snapshot.head_ref).expect("the commits");

    analyze(&snapshot.diff, &files)
}

/// A change where every file is new, so every function in it is a changed symbol.
async fn added(files: &[(&str, &str)]) -> Vec<StepDraft> {
    change(&[("README.md", "# Project\n")], files).await
}

fn names(steps: &[StepDraft]) -> Vec<&str> {
    steps
        .iter()
        .map(|step| step.symbol_name.as_deref().unwrap_or(&step.file_path))
        .collect()
}

fn index_of(steps: &[StepDraft], name: &str) -> usize {
    steps
        .iter()
        .position(|step| step.symbol_name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("a step for {name} in {:?}", names(steps)))
}

fn depends_on<'a>(steps: &'a [StepDraft], name: &str) -> Vec<&'a str> {
    steps[index_of(steps, name)]
        .depends_on
        .iter()
        .map(|&used| names(steps)[used])
        .collect()
}

#[laravel::test]
async fn what_is_used_comes_before_what_uses_it(_app: Application) {
    let steps = added(&[(
        "src/lib.rs",
        "pub fn b() -> u8 {\n    a() + 1\n}\n\npub fn a() -> u8 {\n    1\n}\n",
    )])
    .await;

    assert_eq!(names(&steps), ["a", "b"]);
    assert_eq!(depends_on(&steps, "b"), ["a"]);
    assert!(depends_on(&steps, "a").is_empty());
}

#[laravel::test]
async fn ties_keep_the_file_and_position_order(_app: Application) {
    let steps = added(&[
        ("src/first.rs", "pub fn zeta() {}\n\npub fn alpha() {}\n"),
        ("src/second.rs", "pub fn middle() {}\n"),
    ])
    .await;

    assert_eq!(names(&steps), ["zeta", "alpha", "middle"]);
}

#[laravel::test]
async fn a_symbol_waits_for_what_it_imports_from_another_file(_app: Application) {
    let steps = added(&[
        (
            "src/app.rs",
            "use crate::util::helper;\n\npub fn run() -> u8 {\n    helper()\n}\n",
        ),
        ("src/util.rs", "pub fn helper() -> u8 {\n    1\n}\n"),
    ])
    .await;

    // The `use` line is a block of its own and stays where its file puts it...
    assert_eq!(names(&steps), ["src/app.rs", "helper", "run"]);
    assert_eq!(depends_on(&steps, "run"), ["helper"]);
}

#[laravel::test]
async fn paths_and_methods_called_on_self_resolve_to_their_type(_app: Application) {
    let steps = added(&[(
        "src/lib.rs",
        "\
pub struct Cart {
    pub items: Vec<u8>,
}

impl Cart {
    pub fn total(&self) -> u8 {
        self.subtotal() + Self::fee()
    }

    pub fn subtotal(&self) -> u8 {
        self.items.iter().sum()
    }

    pub fn fee() -> u8 {
        1
    }
}

pub fn checkout() -> u8 {
    Cart::fee()
}
",
    )])
    .await;

    // The methods come after their type, and `total` after the two methods it calls...
    assert_eq!(
        names(&steps),
        ["Cart", "Cart::subtotal", "Cart::fee", "Cart::total", "checkout"]
    );
    assert_eq!(
        depends_on(&steps, "Cart::total"),
        ["Cart", "Cart::subtotal", "Cart::fee"]
    );
    assert_eq!(depends_on(&steps, "checkout"), ["Cart::fee"]);
}

#[laravel::test]
async fn a_type_in_a_signature_is_a_dependency(_app: Application) {
    let steps = added(&[(
        "src/lib.rs",
        "pub fn describe(shape: &Shape) -> u8 {\n    0\n}\n\npub enum Shape {\n    Dot,\n}\n",
    )])
    .await;

    assert_eq!(names(&steps), ["Shape", "describe"]);
}

#[laravel::test]
async fn an_enum_variant_depends_on_its_enum(_app: Application) {
    let steps = added(&[(
        "src/lib.rs",
        "pub fn dot() -> Shape {\n    Shape::Dot\n}\n\npub enum Shape {\n    Dot,\n}\n",
    )])
    .await;

    assert_eq!(names(&steps), ["Shape", "dot"]);
}

#[laravel::test]
async fn local_variables_and_ambiguous_names_are_not_dependencies(_app: Application) {
    let steps = added(&[(
        "src/lib.rs",
        "\
pub fn first(value: &[u8]) -> usize {
    let second = 1;
    value.len() + second
}

pub fn second() -> u8 {
    2
}

pub struct Holder;

impl Holder {
    pub fn len(&self) -> u8 {
        0
    }
}

pub struct Other;

impl Other {
    pub fn len(&self) -> u8 {
        1
    }
}
",
    )])
    .await;

    // `second` is a variable there, and `len` could be either method...
    assert!(depends_on(&steps, "first").is_empty());
}

#[laravel::test]
async fn a_method_on_an_unknown_value_counts_only_when_its_type_is_named_there(_app: Application) {
    let steps = added(&[(
        "src/lib.rs",
        "\
pub fn remove(purchase: &Record) {
    purchase.delete();
}

pub fn register(routes: &mut Router) {
    routes.delete(\"/records\");
}

pub fn authorize(policy: &Policy) -> bool {
    policy.delete()
}

pub struct Record;

pub struct Policy;

impl Policy {
    pub fn delete(&self) -> bool {
        true
    }
}
",
    )])
    .await;

    // Only `authorize` names `Policy`; calling `delete` on some other value says nothing about it...
    assert_eq!(depends_on(&steps, "remove"), ["Record"]);
    assert!(depends_on(&steps, "register").is_empty());
    assert_eq!(depends_on(&steps, "authorize"), ["Policy", "Policy::delete"]);
}

#[laravel::test]
async fn a_path_still_finds_a_type_that_its_module_re_exports(_app: Application) {
    let steps = added(&[
        (
            "src/handlers.rs",
            "use crate::models::Policy;\n\npub fn destroy() -> bool {\n    check(Policy::delete)\n}\n",
        ),
        (
            "src/models/policy.rs",
            "pub struct Policy;\n\nimpl Policy {\n    pub fn delete(&self) -> bool {\n        true\n    }\n}\n",
        ),
    ])
    .await;

    assert!(depends_on(&steps, "destroy").contains(&"Policy::delete"));
}

#[laravel::test]
async fn a_function_that_calls_itself_is_not_a_cycle(_app: Application) {
    let steps = added(&[(
        "src/lib.rs",
        "pub fn countdown(n: u8) -> u8 {\n    if n == 0 { 0 } else { countdown(n - 1) }\n}\n",
    )])
    .await;

    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].kind, StepKind::Symbol);
    assert!(steps[0].depends_on.is_empty());
}

#[laravel::test]
async fn symbols_that_use_each_other_become_one_cycle_group(_app: Application) {
    let steps = added(&[
        (
            "src/lib.rs",
            "\
pub fn start() -> bool {
    is_even(4)
}

pub fn is_even(n: u8) -> bool {
    n == 0 || is_odd(n - 1)
}

pub fn is_odd(n: u8) -> bool {
    n != 0 && is_even(n - 1)
}

pub fn unrelated() {}
",
        ),
        ("src/more.rs", "pub fn base() {}\n"),
    ])
    .await;

    assert_eq!(names(&steps), ["is_even, is_odd", "start", "unrelated", "base"]);

    let group = &steps[0];

    assert_eq!(group.kind, StepKind::CycleGroup);
    assert_eq!(group.symbol_kind, None);
    assert_eq!(group.file_path, "src/lib.rs");
    assert_eq!(group.lines_changed, 6);
    assert!(group.diff.starts_with("diff --git a/src/lib.rs b/src/lib.rs\n@@"));
    assert!(group.diff.contains("+pub fn is_even") && group.diff.contains("+pub fn is_odd"));

    // Whoever uses a member depends on the whole group...
    assert_eq!(steps[1].depends_on, [0]);
}

#[laravel::test]
async fn a_cycle_across_files_keeps_each_diff_under_its_file(_app: Application) {
    let steps = added(&[
        ("src/a.rs", "use crate::b::ping;\n\npub fn pong() {\n    ping()\n}\n"),
        ("src/b.rs", "use crate::a::pong;\n\npub fn ping() {\n    pong()\n}\n"),
    ])
    .await;

    let groups: Vec<_> = steps.iter().filter(|step| step.kind == StepKind::CycleGroup).collect();

    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].symbol_name.as_deref(), Some("pong, ping"));
    assert_eq!(groups[0].diff.matches("diff --git").count(), 2);
    assert!(groups[0].diff.contains("diff --git a/src/b.rs b/src/b.rs\n"));
}

#[laravel::test]
async fn steps_without_a_symbol_keep_their_place(_app: Application) {
    let steps = added(&[
        ("docs/notes.md", "Notes\n"),
        ("src/a.rs", "use crate::z::helper;\n\npub fn run() {\n    helper()\n}\n"),
        ("src/z.rs", "pub fn helper() {}\n"),
    ])
    .await;

    // The notes and the `use` line stay in file order; only the symbols move...
    assert_eq!(names(&steps), ["docs/notes.md", "src/a.rs", "helper", "run"]);
}

const ARITHMETIC: &str = "\
pub fn add(a: u8, b: u8) -> u8 {
    a + b
}

pub fn sub(a: u8, b: u8) -> u8 {
    a - b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds() {
        assert_eq!(add(1, 2), 3);
    }

    #[test]
    fn subtracts() {
        assert_eq!(sub(2, 1), 1);
    }

    #[test]
    fn does_both() {
        assert_eq!(sub(add(1, 2), 1), 2);
    }

    #[test]
    fn tests_nothing_in_particular() {
        assert!(true);
    }
}
";

#[laravel::test]
async fn each_test_follows_the_symbol_it_tests(_app: Application) {
    let steps = added(&[("src/lib.rs", ARITHMETIC)]).await;

    // A test that covers several symbols follows the last of them, and the ones that cover none go last (the
    // `tests` module among them, as it only holds a `use`)...
    assert_eq!(
        names(&steps),
        [
            "add",
            "tests::adds",
            "sub",
            "tests::subtracts",
            "tests::does_both",
            "tests",
            "tests::tests_nothing_in_particular",
        ]
    );

    assert_eq!(steps[1].tests, Some(0));
    assert_eq!(steps[3].tests, Some(2));
    assert_eq!(steps[4].tests, Some(2));
    assert_eq!(steps[5].tests, None);
    assert_eq!(steps[6].tests, None);
    assert_eq!(depends_on(&steps, "tests::does_both"), ["add", "sub"]);
    assert!(steps[0].tests.is_none());
}

#[laravel::test]
async fn tests_in_their_own_files_find_the_crate_by_name(_app: Application) {
    let steps = added(&[
        ("src/cart.rs", "pub fn total() -> u8 {\n    1\n}\n"),
        ("src/zeta.rs", "pub fn other() {}\n"),
        (
            "tests/cart.rs",
            "use app::cart::total;\n\n#[test]\nfn totals() {\n    assert_eq!(total(), 1);\n}\n",
        ),
    ])
    .await;

    // The test stops at `total`, ahead of the symbols that come later in file order...
    assert_eq!(names(&steps), ["total", "totals", "other", "tests/cart.rs"]);
    assert_eq!(steps[1].tests, Some(0));
}

#[laravel::test]
async fn test_helpers_come_before_the_tests_that_use_them(_app: Application) {
    let steps = added(&[(
        "src/lib.rs",
        "\
pub fn add(a: u8, b: u8) -> u8 {
    a + b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds() {
        assert_eq!(fixture(), 3);
    }

    fn fixture() -> u8 {
        add(1, 2)
    }
}
",
    )])
    .await;

    assert_eq!(names(&steps), ["add", "tests::fixture", "tests::adds", "tests"]);
    assert_eq!(steps[2].tests, Some(0));
    assert_eq!(depends_on(&steps, "tests::adds"), ["tests::fixture"]);
}

#[laravel::test]
async fn every_step_depends_only_on_steps_before_it(_app: Application) {
    let steps = added(&[("src/lib.rs", ARITHMETIC)]).await;

    for (index, step) in steps.iter().enumerate() {
        assert!(
            step.depends_on.iter().all(|&used| used < index),
            "{:?}",
            step.symbol_name
        );
    }
}

#[laravel::test]
async fn a_removed_symbol_keeps_the_dependencies_it_had(_app: Application) {
    let steps = change(
        &[(
            "src/lib.rs",
            "pub fn gone() -> u8 {\n    kept()\n}\n\npub fn kept() -> u8 {\n    1\n}\n",
        )],
        &[("src/lib.rs", "pub fn kept() -> u8 {\n    2\n}\n")],
    )
    .await;

    assert_eq!(names(&steps), ["kept", "gone"]);
    assert_eq!(depends_on(&steps, "gone"), ["kept"]);
}

/// A repository whose `feature` branch adds a function, a function that uses it and a test of the second.
async fn repository_with_dependencies() -> (GitRepository, Repository) {
    let git = GitRepository::new().await;
    git.commit_files("Add the library", &[("README.md", "# Project\n")])
        .await;
    git.git(&["switch", "--create", "feature"]).await;
    git.commit_files(
        "Add the checkout",
        &[(
            "src/lib.rs",
            "\
pub fn checkout() -> u8 {
    fee() + 1
}

pub fn fee() -> u8 {
    1
}

#[test]
fn checks_out() {
    assert_eq!(checkout(), 2);
}
",
        )],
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
async fn the_saved_script_records_dependencies_and_tests(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_dependencies().await;
    let review = open_review(&app, &repository).await?;
    let round = review.rounds().first_or_fail().await?;

    let steps = round.steps().order_by(Step::position).get().await?;
    let names: Vec<_> = steps
        .iter()
        .map(|step| step.symbol_name.as_deref().unwrap_or(""))
        .collect();

    assert_eq!(names, ["fee", "checkout", "checks_out"]);

    let (fee, checkout, test) = (&steps[0], &steps[1], &steps[2]);

    assert_eq!(fee.tests_step_id, None);
    assert_eq!(test.tests_step_id, Some(checkout.id));

    let ids: Vec<u64> = steps.iter().map(|step| step.id).collect();
    let links: Vec<(u64, u64)> = db::table("step_dependencies")
        .filter(col("step_id").is_in(&ids))
        .order_by("step_id")
        .get()
        .await?;

    assert_eq!(links, [(checkout.id, fee.id), (test.id, checkout.id)]);

    // Analyzing again starts the dependencies over, instead of piling them up...
    app.job(app::jobs::AnalyzeRound {
        round: round.clone(),
        model: "sonnet".to_owned(),
    })
    .await
    .assert_succeeded();

    let again = db::table("step_dependencies").count().await?;

    assert_eq!(again, 2);

    Ok(())
}

#[laravel::test]
async fn the_step_pages_carry_what_each_step_depends_on(app: Application) -> laravel::Result<()> {
    let (_git, repository) = repository_with_dependencies().await;
    let review = open_review(&app, &repository).await?;
    let round = review.rounds().first_or_fail().await?;
    let steps = round.steps().order_by(Step::position).get().await?;
    let (fee, checkout) = (&steps[0], &steps[1]);

    app.get(&route!(steps::show, (&review, checkout))?)
        .await
        .assert_inertia()
        .equals(&format!("dependencies.{}.0", checkout.id), fee.id);

    app.get(&route!(app::http::handlers::reviews::show, &review)?)
        .await
        .assert_inertia()
        .equals(&format!("dependencies.{}.0", checkout.id), fee.id);

    Ok(())
}
