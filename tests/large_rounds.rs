mod support;

use app::jobs::{AnalyzeRound, TitleParts};
use app::models::{
    AgentRun, Decision, Repository, RepositorySettings, Review, ReviewRound, RoundPart, RoundStatus, RunPurpose, Split,
    Step, StepKind, TitlesStatus,
};
use app::parts;
use laravel::db::{self, values};
use laravel::model::{create, update};
use laravel::process;
use laravel::queue;
use laravel::testing::prelude::*;
use support::GitRepository;

/// A step to make: what it is called (none for a block), its file, and the places of the steps it uses.
#[derive(Clone, Copy, Default)]
struct Draft {
    name: Option<&'static str>,
    file: &'static str,
    uses: &'static [usize],
    tests: Option<usize>,
    kind: Option<StepKind>,
    seconds: u32,
}

fn symbol(name: &'static str, file: &'static str, uses: &'static [usize]) -> Draft {
    Draft {
        name: Some(name),
        file,
        uses,
        ..Draft::default()
    }
}

fn block(file: &'static str) -> Draft {
    Draft {
        file,
        ..Draft::default()
    }
}

struct Fixture {
    review: Review,
    round: ReviewRound,
    steps: Vec<Step>,
}

impl Fixture {
    /// An open round with those steps, in a repository with those limits.
    async fn new(max_steps: u32, max_minutes: u32, drafts: &[Draft]) -> laravel::Result<Self> {
        let mut repository = Repository::factory().create().await?;
        let settings = RepositorySettings { max_steps, max_minutes };
        update!(repository { settings }).await?;
        let review = Review::factory().for_(Review::repository, &repository).create().await?;
        let mut round = ReviewRound::factory()
            .for_(ReviewRound::review, &review)
            .create()
            .await?;
        let minutes = drafts.iter().map(|draft| draft.seconds).sum::<u32>().div_ceil(60);
        update!(round {
            estimated_minutes: minutes
        })
        .await?;
        let mut steps: Vec<Step> = Vec::new();

        for (index, draft) in drafts.iter().enumerate() {
            let kind = draft.kind.unwrap_or(match draft.name {
                Some(_) => StepKind::Symbol,
                None => StepKind::Hunk,
            });
            let mut step = Step::factory()
                .for_(Step::round, &round)
                .state(move |step, _| step.position(index as u32 + 1).kind(kind))
                .create()
                .await?;
            update!(step {
                file_path: draft.file,
                symbol_name: draft.name.map(str::to_owned),
                estimated_seconds: draft.seconds,
                tests_step_id: draft.tests.map(|tested| steps[tested].id),
            })
            .await?;

            for &used in draft.uses {
                db::table("step_dependencies")
                    .insert(values! { step_id: step.id, depends_on_step_id: steps[used].id })
                    .await?;
            }

            steps.push(step);
        }

        Ok(Self { review, round, steps })
    }

    fn url(&self) -> String {
        format!("/reviews/{}", self.review.id)
    }

    /// The parts the page offers, by the names of their steps, or the files of the ones without a name.
    async fn proposal(&self) -> laravel::Result<Option<Vec<Vec<String>>>> {
        let round = ReviewRound::find_or_fail(self.round.id).await?;
        let limits = Repository::find_or_fail(self.review.repository_id).await?.settings;
        let steps = self.script().await?;
        let dependencies = app::actions::steps::dependencies(&steps).await?;

        Ok(parts::propose(&round, &steps, &dependencies, &limits).map(|parts| {
            parts
                .iter()
                .map(|part| {
                    part.iter()
                        .filter_map(|id| steps.iter().find(|step| step.id == *id))
                        .map(name)
                        .collect()
                })
                .collect()
        }))
    }

    async fn script(&self) -> laravel::Result<Vec<Step>> {
        self.round.steps().order_by(Step::position).get().await
    }

    async fn choose(&self, app: &Application, divided: bool) -> laravel::testing::TestResponse {
        app.put(format!("{}/split", self.url()))
            .from(&self.url())
            .json(json!({ "divided": divided }))
            .await
    }
}

fn name(step: &Step) -> String {
    step.symbol_name.clone().unwrap_or_else(|| step.file_path.clone())
}

fn names(steps: &[Step]) -> Vec<String> {
    steps.iter().map(name).collect()
}

/// Two groups that interleave in the script, each with what it uses.
const TWO_GROUPS: [Draft; 4] = [
    Draft {
        name: Some("cart"),
        file: "src/cart.rs",
        uses: &[],
        tests: None,
        kind: None,
        seconds: 30,
    },
    Draft {
        name: Some("user"),
        file: "src/user.rs",
        uses: &[],
        tests: None,
        kind: None,
        seconds: 30,
    },
    Draft {
        name: Some("total"),
        file: "src/total.rs",
        uses: &[0],
        tests: None,
        kind: None,
        seconds: 30,
    },
    Draft {
        name: Some("login"),
        file: "src/login.rs",
        uses: &[1],
        tests: None,
        kind: None,
        seconds: 30,
    },
];

fn titles(titles: &[&str]) -> String {
    let output = json!({ "titles": titles });

    format!(
        "{}\n",
        json!({
            "type": "result", "subtype": "success", "is_error": false, "session_id": "s1",
            "result": output.to_string(), "structured_output": output,
        })
    )
}

#[laravel::test]
async fn independent_groups_become_parts(_app: Application) -> laravel::Result<()> {
    let fixture = Fixture::new(2, 60, &TWO_GROUPS).await?;

    assert_eq!(
        fixture.proposal().await?,
        Some(vec![
            vec!["cart".to_owned(), "total".to_owned()],
            vec!["user".to_owned(), "login".to_owned()],
        ])
    );

    Ok(())
}

#[laravel::test]
async fn a_group_over_the_limit_is_cut_along_the_script(_app: Application) -> laravel::Result<()> {
    let fixture = Fixture::new(
        2,
        60,
        &[
            symbol("a", "src/a.rs", &[]),
            symbol("b", "src/b.rs", &[0]),
            symbol("c", "src/c.rs", &[1]),
            symbol("d", "src/d.rs", &[2]),
            symbol("e", "src/e.rs", &[3]),
        ],
    )
    .await?;

    let parts = fixture.proposal().await?.unwrap_or_default();

    assert_eq!(parts.concat(), ["a", "b", "c", "d", "e"]);
    assert_eq!(parts.len(), 3);
    assert!(parts.iter().all(|part| part.len() <= 2));

    Ok(())
}

#[laravel::test]
async fn a_cut_never_parts_a_test_from_what_it_tests(_app: Application) -> laravel::Result<()> {
    let test = |name, tested, uses| Draft {
        tests: Some(tested),
        ..symbol(name, "tests/all.rs", uses)
    };
    let fixture = Fixture::new(
        3,
        60,
        &[
            symbol("a", "src/a.rs", &[]),
            symbol("b", "src/b.rs", &[0]),
            test("tests_b", 1, &[1]),
            symbol("c", "src/c.rs", &[1]),
            test("tests_c", 3, &[3]),
        ],
    )
    .await?;

    let parts = fixture.proposal().await?.unwrap_or_default();

    assert_eq!(parts, [vec!["a", "b", "tests_b"], vec!["c", "tests_c"]]);

    Ok(())
}

#[laravel::test]
async fn small_groups_share_a_part_and_blocks_follow_their_file(_app: Application) -> laravel::Result<()> {
    let fixture = Fixture::new(
        4,
        60,
        &[
            // The imports of a file whose symbols are in two groups, and must not join them...
            block("src/shop.rs"),
            symbol("cart", "src/shop.rs", &[]),
            symbol("user", "src/shop.rs", &[]),
            symbol("total", "src/total.rs", &[1]),
            symbol("login", "src/login.rs", &[2]),
            block("README.md"),
            Draft {
                kind: Some(StepKind::Generated),
                ..block("Cargo.lock")
            },
            block("config/app.toml"),
        ],
    )
    .await?;

    let parts = fixture.proposal().await?.unwrap_or_default();

    assert_eq!(
        parts,
        [
            vec!["src/shop.rs", "cart", "total"],
            vec!["user", "login", "README.md", "Cargo.lock", "config/app.toml"],
        ]
    );

    Ok(())
}

#[laravel::test]
async fn the_time_alone_makes_a_round_large(app: Application) -> laravel::Result<()> {
    let fixture = Fixture::new(40, 1, &TWO_GROUPS).await?;

    app.get(fixture.url())
        .await
        .assert_inertia()
        .equals("round.estimated_minutes", 2)
        .has_count("proposal", 2);

    Ok(())
}

#[laravel::test]
async fn a_round_within_the_limits_is_not_divided(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let mut drafts = TWO_GROUPS.to_vec();
    // It takes no time to review, so it doesn't count...
    drafts.push(Draft {
        kind: Some(StepKind::Generated),
        ..block("Cargo.lock")
    });
    let fixture = Fixture::new(4, 60, &drafts).await?;

    app.get(fixture.url())
        .await
        .assert_inertia()
        .equals("proposal", json!(null));

    fixture.choose(&app, true).await.assert_status(409);

    app.assert_database_empty("round_parts").await;
    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn accepting_puts_the_script_in_parts_and_asks_for_their_titles(app: Application) -> laravel::Result<()> {
    let mut fixture = Fixture::new(2, 60, &TWO_GROUPS).await?;
    let queue = queue::fake();
    update!(fixture.steps[1] {
        decision: Decision::Approved
    })
    .await?;
    update!(fixture.review { model: "haiku" }).await?;

    fixture.choose(&app, true).await.assert_redirect_back_without_errors();

    let parts = fixture.round.parts().order_by(RoundPart::position).get().await?;
    let script = fixture.script().await?;

    assert_eq!(parts.len(), 2);
    assert_eq!(names(&script), ["cart", "total", "user", "login"]);
    assert_eq!(
        script.iter().map(|step| step.position).collect::<Vec<_>>(),
        [1, 2, 3, 4]
    );
    assert_eq!(
        script.iter().map(|step| step.part_id).collect::<Vec<_>>(),
        [parts[0].id, parts[0].id, parts[1].id, parts[1].id].map(Some)
    );
    assert_eq!(script[2].decision, Decision::Approved);
    queue.assert_pushed_where::<TitleParts>(|job| job.round.id == fixture.round.id && job.model == "haiku");

    app.get(fixture.url())
        .await
        .assert_inertia()
        .equals("round.split", "accepted")
        .equals("round.titles_status", "generating")
        .equals("proposal", json!(null))
        .has_count("parts", 2);

    app.get(format!("{}/steps/{}", fixture.url(), script[0].id))
        .await
        .assert_inertia()
        .has_count("parts", 2);

    // Asking twice changes nothing...
    fixture.choose(&app, true).await;

    app.assert_database_count("round_parts", 2).await;
    queue.assert_pushed_times::<TitleParts>(1);

    Ok(())
}

#[laravel::test]
async fn the_reviewer_can_refuse_the_parts_and_change_their_mind(app: Application) -> laravel::Result<()> {
    let fixture = Fixture::new(2, 60, &TWO_GROUPS).await?;
    let _queue = queue::fake();

    fixture.choose(&app, false).await;

    // The proposal is still there for the page to offer it again...
    app.get(fixture.url())
        .await
        .assert_inertia()
        .equals("round.split", "declined")
        .has_count("proposal", 2);

    fixture.choose(&app, true).await;
    fixture.choose(&app, false).await;

    let round = ReviewRound::find_or_fail(fixture.round.id).await?;
    let script = fixture.script().await?;

    assert_eq!(round.split, Some(Split::Declined));
    assert_eq!(round.titles_status, None);
    assert_eq!(names(&script), ["cart", "user", "total", "login"]);
    assert_eq!(
        script.iter().map(|step| step.position).collect::<Vec<_>>(),
        [1, 2, 3, 4]
    );
    assert!(script.iter().all(|step| step.part_id.is_none()));
    app.assert_database_empty("round_parts").await;

    Ok(())
}

#[laravel::test]
async fn a_round_that_is_over_keeps_its_script(app: Application) -> laravel::Result<()> {
    let mut fixture = Fixture::new(2, 60, &TWO_GROUPS).await?;
    update!(fixture.round {
        status: RoundStatus::Closed
    })
    .await?;

    fixture.choose(&app, true).await.assert_status(409);
    app.get(fixture.url())
        .await
        .assert_inertia()
        .equals("proposal", json!(null));

    // The end of the round still says that it was too large...
    app.get(format!("{}/batch", fixture.url()))
        .await
        .assert_inertia()
        .equals("is_large", true);

    Ok(())
}

#[laravel::test]
async fn the_ai_names_the_parts(app: Application) -> laravel::Result<()> {
    let fixture = Fixture::new(2, 60, &TWO_GROUPS).await?;
    let queue = queue::fake();
    fixture.choose(&app, true).await;
    drop(queue);

    let processes = process::fake().with("*claude *", titles(&["Total do carrinho", "Entrada do usuário."]));
    let round = ReviewRound::find_or_fail(fixture.round.id).await?;

    app.job(TitleParts {
        round,
        model: "haiku".to_owned(),
    })
    .await
    .assert_succeeded();

    processes.assert_ran_where(|process| {
        let prompt = String::from_utf8_lossy(process.input().unwrap_or_default()).into_owned();

        prompt.contains("### Parte 1\n\n- `cart` em src/cart.rs") && prompt.contains("### Parte 2\n\n- `user`")
    });

    let parts = fixture.round.parts().order_by(RoundPart::position).get().await?;
    let round = ReviewRound::find_or_fail(fixture.round.id).await?;
    let run = AgentRun::query().first_or_fail().await?;

    assert_eq!(parts[0].title.as_deref(), Some("Total do carrinho"));
    assert_eq!(parts[1].title.as_deref(), Some("Entrada do usuário"));
    assert_eq!(round.titles_status, Some(TitlesStatus::Ready));
    assert_eq!(run.purpose, RunPurpose::TitleParts);

    Ok(())
}

#[laravel::test]
async fn the_titles_can_be_asked_for_again_after_a_failure(app: Application) -> laravel::Result<()> {
    let fixture = Fixture::new(2, 60, &TWO_GROUPS).await?;
    let queue = queue::fake();
    let titles_url = format!("{}/part-titles", fixture.url());

    app.post(&titles_url).await.assert_status(409);
    fixture.choose(&app, true).await;
    app.post(&titles_url).await.assert_status(409);

    {
        // One title for two parts...
        let _processes = process::fake().with("*claude *", titles(&["Tudo"]));

        parts::title(ReviewRound::find_or_fail(fixture.round.id).await?, "haiku").await?;
    }

    let round = ReviewRound::find_or_fail(fixture.round.id).await?;

    assert_eq!(round.titles_status, Some(TitlesStatus::Failed));
    assert!(round.titles_error.is_some());

    app.post(&titles_url).from(&fixture.url()).await;

    let round = ReviewRound::find_or_fail(fixture.round.id).await?;

    assert_eq!(round.titles_status, Some(TitlesStatus::Generating));
    assert_eq!(round.titles_error, None);
    queue.assert_pushed_times::<TitleParts>(2);

    Ok(())
}

#[laravel::test]
async fn titles_of_parts_that_are_gone_are_dropped(app: Application) -> laravel::Result<()> {
    let fixture = Fixture::new(2, 60, &TWO_GROUPS).await?;
    let _queue = queue::fake();
    fixture.choose(&app, true).await;
    let earlier = parts::of(&fixture.round).await?;

    fixture.choose(&app, false).await;
    fixture.choose(&app, true).await;
    parts::fail(&earlier, "Interrompida.").await?;

    // The round waits for the titles of its new parts...
    let round = ReviewRound::find_or_fail(fixture.round.id).await?;

    assert_eq!(round.titles_status, Some(TitlesStatus::Generating));

    Ok(())
}

#[laravel::test]
async fn the_estimate_follows_the_time_the_reviewer_takes(app: Application) -> laravel::Result<()> {
    let git = GitRepository::new().await;
    let base_ref = git.rev_parse("HEAD").await;
    git.commit_files(
        "Add the cart",
        &[
            ("src/cart.rs", "pub fn total() -> u8 {\n    1\n}\n"),
            ("Cargo.lock", "version = 1\n"),
        ],
    )
    .await;
    let head_ref = git.rev_parse("HEAD").await;
    let review = Review::factory().create().await?;
    let mut repository = Repository::find_or_fail(review.repository_id).await?;
    update!(repository { path: git.path() }).await?;
    let diff = git.diff(&base_ref, &head_ref).await;
    let round = create!(ReviewRound {
        review: &review,
        number: 1u32,
        base_ref,
        head_ref,
        diff_snapshot: diff,
        status: RoundStatus::Analyzing,
    })
    .await?;
    let analyze = async || {
        app.job(AnalyzeRound {
            round: ReviewRound::find_or_fail(round.id).await?,
            model: "haiku".to_owned(),
        })
        .await
        .assert_succeeded();

        let steps = round.steps().order_by(Step::position).get().await?;
        let minutes = ReviewRound::find_or_fail(round.id).await?.estimated_minutes;
        let seconds = |kind: StepKind| {
            steps
                .iter()
                .find(|step| step.kind == kind)
                .and_then(|step| step.estimated_seconds)
        };

        Ok::<_, laravel::Error>((seconds(StepKind::Symbol), seconds(StepKind::Generated), minutes))
    };

    // Without a history, a step has a fixed time and each of its 3 lines adds to it...
    assert_eq!(analyze().await?, (Some(46), Some(0), Some(1)));

    let history = async |count: u32, language: &'static str, seconds: u32| {
        let earlier = ReviewRound::factory().create().await?;

        for position in 1..=count {
            let mut step = Step::factory()
                .for_(Step::round, &earlier)
                .state(move |step, _| step.position(position).language(language).lines_changed(3u32))
                .create()
                .await?;
            update!(step {
                decision: Decision::Approved,
                time_spent_seconds: seconds
            })
            .await?;
        }

        Ok::<_, laravel::Error>(())
    };

    // Too few steps say nothing yet...
    history(4, "php", 92).await?;
    assert_eq!(analyze().await?.0, Some(46));

    // Steps of the same kind in another language count while there is none in this one...
    history(1, "php", 92).await?;
    assert_eq!(analyze().await?, (Some(92), Some(0), Some(2)));

    history(5, "rust", 460).await?;
    assert_eq!(analyze().await?, (Some(460), Some(0), Some(8)));

    Ok(())
}
