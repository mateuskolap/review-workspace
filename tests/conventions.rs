mod support;

use app::explanations;
use app::http::handlers::reviews::conventions;
use app::models::{
    ConventionFinding, Intent, Repository, Review, ReviewRound, RoundStatus, Step, StepKind, SymbolKind,
};
use laravel::model::{create, update};
use laravel::process::{self, Invocation};
use laravel::testing::prelude::*;
use serde_json::Value;
use support::GitRepository;

const SKILL: &str = ".agents/skills/rust-style/SKILL.md";
const OTHER_SKILL: &str = ".claude/skills/testing/SKILL.md";
const COMMAND: &str = ".claude/commands/db/reset.md";

/// A repository with instructions, two skills and a command, whose `feature` branch adds an `unwrap`.
async fn repository_with_conventions() -> GitRepository {
    let git = GitRepository::new().await;

    git.commit_files(
        "Add the library",
        &[
            ("src/lib.rs", "pub fn run() -> u8 {\n    1\n}\n"),
            ("AGENTS.md", "# Projeto\n\nEscreva comentários em inglês.\n"),
            ("CLAUDE.md", "@AGENTS.md\n"),
            (
                SKILL,
                "---\nname: rust-style\ndescription: >\n  How to write Rust here:\n  errors and names.\nlicense: MIT\n---\n\n# \
                 Rust\n\n- Never call `unwrap`.\n",
            ),
            (
                OTHER_SKILL,
                "---\nname: \"tests\"\ndescription: 'How to test'\n---\nUse fakes.\n",
            ),
            (COMMAND, "Drop the database.\n"),
            ("docs/skills/other/SKILL.md", "Not a skill of the project.\n"),
        ],
    )
    .await;
    git.git(&["switch", "--create", "feature"]).await;
    git.commit_files(
        "Read the number",
        &[("src/lib.rs", "pub fn run() -> u8 {\n    \"1\".parse().unwrap()\n}\n")],
    )
    .await;

    git
}

/// An open review of `feature` with one step, made by an agent that loaded `skills`, or by nobody knows whom.
async fn review_of(git: &GitRepository, skills: Option<&[&str]>) -> laravel::Result<(Review, Step)> {
    let repository = create!(Repository {
        name: "project",
        path: git.path(),
        default_branch: "main",
    })
    .await?;
    let mut review = Review::factory().for_(Review::repository, &repository).create().await?;

    if let Some(skills) = skills {
        let intent = Intent {
            requests: Vec::new(),
            plan: None,
            skills: skills.iter().map(|&skill| skill.to_owned()).collect(),
            left_out: 0,
        };
        update!(review { intent: Some(intent) }).await?;
    }

    let round = create!(ReviewRound {
        review: &review,
        number: 1u32,
        base_ref: git.rev_parse("main").await,
        head_ref: git.rev_parse("feature").await,
        diff_snapshot: "",
        status: RoundStatus::InReview,
    })
    .await?;
    let step = Step::factory()
        .for_(Step::round, &round)
        .state(|step, _| {
            step.kind(StepKind::Symbol)
                .symbol_kind(SymbolKind::Function)
                .diff("@@ -1,3 +1,3 @@\n pub fn run() -> u8 {\n-    1\n+    \"1\".parse().unwrap()\n }\n")
                .lines_changed(2u32)
        })
        .create()
        .await?;

    Ok((review, step))
}

/// What Claude Code prints for an explanation with the given violations.
fn answer(applied: &[&str], violations: Value) -> String {
    let output = json!({
        "summary": "Lê o número de um texto.",
        "changes": { "D1": "Tira o valor.", "I1": "Lê o valor." },
        "impacts": [],
        "conventions": { "applied": applied, "violations": violations },
    });

    format!(
        "{}\n",
        json!({
            "type": "result", "subtype": "success", "is_error": false, "session_id": "session",
            "result": "", "structured_output": output,
        })
    )
}

fn input(process: &Invocation) -> String {
    String::from_utf8_lossy(process.input().unwrap_or_default()).into_owned()
}

#[laravel::test]
async fn the_reviewed_repository_shows_its_conventions(app: Application) -> laravel::Result<()> {
    let git = repository_with_conventions().await;
    let (review, _step) = review_of(&git, Some(&["rust-style", "/db:reset"])).await?;
    // Only what is in the reviewed commit counts...
    git.write("AGENTS.md", "Changed since.\n");

    app.get(&route!(conventions::index, &review)?)
        .await
        .assert_ok()
        .assert_exact_json(json!([
            {
                "path": "AGENTS.md",
                "kind": "instructions",
                "name": "AGENTS.md",
                "description": null,
                "content": "# Projeto\n\nEscreva comentários em inglês.",
                "loaded_by_agent": null,
            },
            {
                "path": SKILL,
                "kind": "skill",
                "name": "rust-style",
                "description": "How to write Rust here: errors and names.",
                "content": "# Rust\n\n- Never call `unwrap`.",
                "loaded_by_agent": true,
            },
            {
                "path": OTHER_SKILL,
                "kind": "skill",
                "name": "tests",
                "description": "How to test",
                "content": "Use fakes.",
                "loaded_by_agent": false,
            },
            {
                "path": COMMAND,
                "kind": "command",
                "name": "db:reset",
                "description": null,
                "content": "Drop the database.",
                "loaded_by_agent": true,
            },
        ]));

    Ok(())
}

#[laravel::test]
async fn conventions_of_a_repository_that_moved_cannot_be_read(app: Application) -> laravel::Result<()> {
    let round = ReviewRound::factory().create().await?;
    let review = Review::find_or_fail(round.review_id).await?;

    app.get(&route!(conventions::index, &review)?).await.assert_status(409);

    Ok(())
}

#[laravel::test]
async fn a_step_that_breaks_a_rule_shows_the_skill_and_the_rule(app: Application) -> laravel::Result<()> {
    let git = repository_with_conventions().await;
    let (review, step) = review_of(&git, Some(&["tests"])).await?;
    let processes = process::fake().with(
        "*claude *",
        answer(
            &[SKILL],
            json!([
                { "source": SKILL, "rule": "Não chamar `unwrap`.", "message": "A linha 2 chama `unwrap`." },
                { "source": "AGENTS.md", "rule": "Comentários em inglês.", "message": "O comentário está em português." },
                { "source": "invented.md", "rule": "?", "message": "?" },
            ]),
        ),
    );

    explanations::explain(step.clone(), "sonnet").await?;

    processes.assert_ran_where(|process| {
        let prompt = input(process);
        let arguments: Vec<_> = process.arguments().iter().map(|part| part.to_string_lossy()).collect();
        let schema = arguments.iter().position(|part| part == "--json-schema").unwrap() + 1;
        let schema: Value = serde_json::from_str(&arguments[schema]).unwrap();
        let conventions = &schema["properties"]["conventions"]["properties"];

        prompt.contains("Escreva comentários em inglês.")
            && prompt.contains(&format!(
                "- `{SKILL}` (rust-style): How to write Rust here: errors and names."
            ))
            && !prompt.contains("Never call `unwrap`")
            && conventions["applied"]["items"]["enum"] == json!(["AGENTS.md", SKILL, OTHER_SKILL, COMMAND])
    });

    app.get(format!("/reviews/{}/steps/{}", review.id, step.id))
        .await
        .assert_inertia()
        .has_count("convention_findings", 2)
        .equals("convention_findings.0.skill_path", SKILL)
        .equals("convention_findings.0.rule", "Não chamar `unwrap`.")
        .equals("convention_findings.0.message", "A linha 2 chama `unwrap`.")
        .equals("convention_findings.0.skill_loaded_by_agent", false)
        .equals("convention_findings.1.skill_loaded_by_agent", json!(null))
        .equals("explanation.conventions", json!([SKILL]));

    Ok(())
}

#[laravel::test]
async fn explaining_again_replaces_the_findings(_app: Application) -> laravel::Result<()> {
    let git = repository_with_conventions().await;
    let (_review, step) = review_of(&git, None).await?;
    let violation = json!([{ "source": SKILL, "rule": "Não chamar `unwrap`.", "message": "A linha 2 chama." }]);
    let _processes = process::fake().with(
        "*claude *",
        process::sequence([
            answer(&[SKILL], violation.clone()),
            answer(&[SKILL], violation),
            answer(&[SKILL], json!([])),
        ]),
    );

    explanations::explain(step.clone(), "sonnet").await?;
    explanations::explain(step.clone(), "sonnet").await?;

    let finding = ConventionFinding::query().first_or_fail().await?;
    assert_eq!(ConventionFinding::query().count().await?, 1);
    assert_eq!(finding.skill_loaded_by_agent, None);

    explanations::explain(step, "sonnet").await?;
    assert_eq!(ConventionFinding::query().count().await?, 0);

    Ok(())
}
