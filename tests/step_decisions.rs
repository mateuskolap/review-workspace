use app::http::handlers::reviews::steps;
use app::models::{
    ChangeRequest, ChangeType, Decision, RequestKind, Review, ReviewRound, RoundStatus, Step, StepKind, SymbolKind,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

/// A review whose first round is open, with three steps of Rust code.
async fn open_review() -> laravel::Result<(Review, ReviewRound, Vec<Step>)> {
    let review = Review::factory().create().await?;
    let round = create!(ReviewRound {
        review: &review,
        number: 1u32,
        base_ref: "base",
        head_ref: "head",
        diff_snapshot: "",
        status: RoundStatus::InReview,
    })
    .await?;

    let mut created = Vec::new();

    for (position, name) in ["one", "two", "three"].into_iter().enumerate() {
        let step = create!(Step {
            round: &round,
            position: position as u32 + 1,
            kind: StepKind::Symbol,
            language: "rust",
            file_path: "src/lib.rs",
            symbol_name: name,
            symbol_kind: SymbolKind::Function,
            change_type: ChangeType::Modified,
            diff: format!("@@ -1 +1 @@\n-fn {name}() {{}}\n+fn {name}() -> u8 {{ 1 }}\n"),
            lines_changed: 2u32,
        })
        .await?;

        created.push(step);
    }

    Ok((review, round, created))
}

fn decision_url(review: &Review, step: &Step) -> String {
    format!("/reviews/{}/steps/{}/decision", review.id, step.id)
}

fn time_url(review: &Review, step: &Step) -> String {
    format!("/reviews/{}/steps/{}/time", review.id, step.id)
}

async fn reload(step: &Step) -> laravel::Result<Step> {
    Step::find_or_fail(step.id).await
}

async fn requests_of(step: &Step) -> laravel::Result<Vec<ChangeRequest>> {
    step.change_requests().get().await
}

#[laravel::test]
async fn the_step_page_shows_the_script_and_the_diff_of_the_current_step(app: Application) -> laravel::Result<()> {
    let (review, _, steps_of_round) = open_review().await?;
    let current = &steps_of_round[1];

    app.get(&route!(steps::show, (&review, current))?)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Steps/Show")
        .has_count("steps", 3)
        .equals("step.symbol_name", "two")
        .equals("step.decision", "pending")
        .equals("diff", current.diff.as_str())
        .equals("change_request", serde_json::Value::Null)
        .missing("steps.0.diff");

    Ok(())
}

#[laravel::test]
async fn the_step_page_carries_the_pending_request_of_the_step(app: Application) -> laravel::Result<()> {
    let (review, _, steps_of_round) = open_review().await?;
    let current = &steps_of_round[0];

    app.put(decision_url(&review, current))
        .form([("decision", "change_requested"), ("body", "Return a Result")])
        .await;

    app.get(&route!(steps::show, (&review, current))?)
        .await
        .assert_inertia()
        .equals("step.decision", "change_requested")
        .equals("change_request.kind", "change")
        .equals("change_request.body", "Return a Result");

    Ok(())
}

#[laravel::test]
async fn a_step_of_another_review_is_not_found(app: Application) -> laravel::Result<()> {
    let (_, _, steps_of_round) = open_review().await?;
    let (other, _, _) = open_review().await?;

    app.get(format!("/reviews/{}/steps/{}", other.id, steps_of_round[0].id))
        .await
        .assert_not_found();

    app.put(decision_url(&other, &steps_of_round[0]))
        .form([("decision", "approved")])
        .await
        .assert_not_found();

    assert_eq!(reload(&steps_of_round[0]).await?.decision, Decision::Pending);

    Ok(())
}

#[laravel::test]
async fn approving_and_marking_a_doubt_record_the_decision_without_a_request(app: Application) -> laravel::Result<()> {
    let (review, _, steps_of_round) = open_review().await?;

    app.put(decision_url(&review, &steps_of_round[0]))
        .form([("decision", "approved")])
        .await
        .assert_redirect_to_route(steps::show, (&review, &steps_of_round[0]));

    app.put(decision_url(&review, &steps_of_round[1]))
        .form([("decision", "doubt")])
        .await;

    assert_eq!(reload(&steps_of_round[0]).await?.decision, Decision::Approved);
    assert_eq!(reload(&steps_of_round[1]).await?.decision, Decision::Doubt);
    assert_eq!(reload(&steps_of_round[2]).await?.decision, Decision::Pending);
    app.assert_database_empty("change_requests").await;

    Ok(())
}

#[laravel::test]
async fn asking_for_a_change_saves_a_pending_request_with_the_text(app: Application) -> laravel::Result<()> {
    let (review, _, steps_of_round) = open_review().await?;
    let step = &steps_of_round[0];

    app.put(decision_url(&review, step))
        .form([("decision", "change_requested"), ("body", "  Return a Result.  ")])
        .await;

    assert_eq!(reload(step).await?.decision, Decision::ChangeRequested);

    let requests = requests_of(step).await?;

    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].kind, RequestKind::Change);
    assert_eq!(requests[0].body.as_deref(), Some("Return a Result."));

    Ok(())
}

#[laravel::test]
async fn asking_for_a_change_requires_the_text(app: Application) -> laravel::Result<()> {
    let (review, _, steps_of_round) = open_review().await?;
    let step = &steps_of_round[0];

    for body in ["", "   "] {
        app.put(decision_url(&review, step))
            .from(&route!(steps::show, (&review, step))?)
            .form([("decision", "change_requested"), ("body", body)])
            .await
            .assert_redirect_back_with_errors(&["body"])
            .assert_invalid_messages(&[("body", "Descreva a alteração")]);
    }

    assert_eq!(reload(step).await?.decision, Decision::Pending);
    app.assert_database_empty("change_requests").await;

    Ok(())
}

#[laravel::test]
async fn asking_for_a_revert_saves_a_request_with_or_without_text(app: Application) -> laravel::Result<()> {
    let (review, _, steps_of_round) = open_review().await?;

    app.put(decision_url(&review, &steps_of_round[0]))
        .form([("decision", "revert_requested")])
        .await;
    app.put(decision_url(&review, &steps_of_round[1]))
        .form([("decision", "revert_requested"), ("body", "Not needed anymore")])
        .await;

    let bare = requests_of(&steps_of_round[0]).await?;
    let explained = requests_of(&steps_of_round[1]).await?;

    assert_eq!(reload(&steps_of_round[0]).await?.decision, Decision::RevertRequested);
    assert_eq!(bare[0].kind, RequestKind::Revert);
    assert_eq!(bare[0].body, None);
    assert_eq!(explained[0].body.as_deref(), Some("Not needed anymore"));

    Ok(())
}

#[laravel::test]
async fn changing_the_request_text_keeps_a_single_request(app: Application) -> laravel::Result<()> {
    let (review, _, steps_of_round) = open_review().await?;
    let step = &steps_of_round[0];

    for body in ["First idea", "Second idea"] {
        app.put(decision_url(&review, step))
            .form([("decision", "change_requested"), ("body", body)])
            .await;
    }

    let requests = requests_of(step).await?;

    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].body.as_deref(), Some("Second idea"));

    Ok(())
}

#[laravel::test]
async fn switching_the_decision_drops_the_request(app: Application) -> laravel::Result<()> {
    let (review, _, steps_of_round) = open_review().await?;
    let step = &steps_of_round[0];

    app.put(decision_url(&review, step))
        .form([("decision", "change_requested"), ("body", "Return a Result")])
        .await;
    app.put(decision_url(&review, step))
        .form([("decision", "approved")])
        .await;

    assert_eq!(reload(step).await?.decision, Decision::Approved);
    app.assert_database_empty("change_requests").await;

    app.put(decision_url(&review, step))
        .form([("decision", "revert_requested")])
        .await;
    app.put(decision_url(&review, step))
        .form([("decision", "change_requested"), ("body", "Keep it, but rename")])
        .await;

    let requests = requests_of(step).await?;

    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].kind, RequestKind::Change);

    Ok(())
}

#[laravel::test]
async fn a_decision_can_be_undone(app: Application) -> laravel::Result<()> {
    let (review, _, steps_of_round) = open_review().await?;
    let step = &steps_of_round[0];

    app.put(decision_url(&review, step))
        .form([("decision", "revert_requested")])
        .await;
    app.put(decision_url(&review, step))
        .form([("decision", "pending")])
        .await;

    assert_eq!(reload(step).await?.decision, Decision::Pending);
    app.assert_database_empty("change_requests").await;

    Ok(())
}

#[laravel::test]
async fn an_unknown_decision_is_rejected(app: Application) -> laravel::Result<()> {
    let (review, _, steps_of_round) = open_review().await?;
    let step = &steps_of_round[0];

    app.put(decision_url(&review, step))
        .from(&route!(steps::show, (&review, step))?)
        .form([("decision", "shrug")])
        .await
        .assert_redirect_back_with_errors(&["decision"]);

    assert_eq!(reload(step).await?.decision, Decision::Pending);

    Ok(())
}

#[laravel::test]
async fn decisions_are_refused_once_the_round_is_not_open(app: Application) -> laravel::Result<()> {
    let (review, mut round, steps_of_round) = open_review().await?;
    let step = &steps_of_round[0];

    laravel::model::update!(round {
        status: RoundStatus::Closed
    })
    .await?;

    app.put(decision_url(&review, step))
        .form([("decision", "approved")])
        .await
        .assert_status(409);

    assert_eq!(reload(step).await?.decision, Decision::Pending);

    Ok(())
}

#[laravel::test]
async fn time_spent_on_a_step_adds_up(app: Application) -> laravel::Result<()> {
    let (review, _, steps_of_round) = open_review().await?;
    let step = &steps_of_round[0];

    for seconds in ["12", "30"] {
        app.put(time_url(&review, step))
            .form([("seconds", seconds)])
            .await
            .assert_no_content();
    }

    assert_eq!(reload(step).await?.time_spent_seconds, 42);
    assert_eq!(reload(&steps_of_round[1]).await?.time_spent_seconds, 0);

    Ok(())
}

#[laravel::test]
async fn implausible_time_is_rejected(app: Application) -> laravel::Result<()> {
    let (review, _, steps_of_round) = open_review().await?;
    let step = &steps_of_round[0];

    for seconds in ["0", "3601", "-5"] {
        app.put(time_url(&review, step))
            .from(&route!(steps::show, (&review, step))?)
            .form([("seconds", seconds)])
            .await
            .assert_redirect_back_with_errors(&["seconds"]);
    }

    assert_eq!(reload(step).await?.time_spent_seconds, 0);

    Ok(())
}

#[laravel::test]
async fn time_is_not_counted_once_the_round_is_not_open(app: Application) -> laravel::Result<()> {
    let (review, mut round, steps_of_round) = open_review().await?;
    let step = &steps_of_round[0];

    laravel::model::update!(round {
        status: RoundStatus::Closed
    })
    .await?;

    app.put(time_url(&review, step))
        .form([("seconds", "10")])
        .await
        .assert_status(409);

    assert_eq!(reload(step).await?.time_spent_seconds, 0);

    Ok(())
}

#[laravel::test]
async fn an_open_round_remembers_the_last_step_opened(app: Application) -> laravel::Result<()> {
    let (review, _, steps_of_round) = open_review().await?;
    let (first, second) = (&steps_of_round[0], &steps_of_round[1]);

    let page = app.get(&route!(steps::show, (&review, first))?).await.assert_inertia();
    app.get(&route!(steps::show, (&review, second))?).await.assert_ok();

    // The first one, still open in another tab, reads part of itself again...
    page.reload_only(&["steps"]).await;

    app.get(format!("/reviews/{}", review.id))
        .await
        .assert_inertia()
        .equals("round.last_step_id", second.id);

    Ok(())
}

#[laravel::test]
async fn looking_at_a_step_of_a_round_that_is_over_is_not_remembered(app: Application) -> laravel::Result<()> {
    let (review, mut round, steps_of_round) = open_review().await?;
    update!(round {
        status: RoundStatus::Closed
    })
    .await?;

    app.get(&route!(steps::show, (&review, &steps_of_round[0]))?)
        .await
        .assert_ok();

    assert_eq!(ReviewRound::find_or_fail(round.id).await?.last_step_id, None);

    Ok(())
}
