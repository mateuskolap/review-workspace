//! What the reviewer asked the agent for, from one round to the next: the round after a batch says which requests were
//! met, and the ones that weren't go again in its own batch.

mod prompt;

use laravel::model::update;
use serde::Serialize;

use crate::actions::rounds::{self, RoundSummary};
use crate::agents::{self, AgentFailed, ClaudeCode, Permissions, Task};
use crate::jobs::EvaluateRequests;
use crate::models::{
    ChangeRequest, Delivery, DeliveryKind, Evaluation, EvaluationStatus, Repository, RequestStatus, Review,
    ReviewRound, RoundStatus, RunPurpose, Step,
};

/// A request with the step it was made on and that step's round.
#[derive(Clone, Debug, Serialize)]
pub struct Asked {
    #[serde(flatten)]
    pub request: ChangeRequest,
    pub step: Step,
    pub round: RoundSummary,
}

/// The requests that go in the round's batch, in script order: the ones made in it, after the ones from earlier rounds
/// that weren't met.
pub async fn of_batch(round: &ReviewRound) -> laravel::Result<Vec<Asked>> {
    // Once the batch is with the agent, the earlier ones went along with it...
    let is_sent = round.status == RoundStatus::BatchSent;
    let requests = all(round.review_id).await?;

    Ok(requests
        .into_iter()
        .filter(|asked| {
            let status = asked.request.status;

            if asked.round.id == round.id {
                return status.is_outstanding();
            }

            is_followed(asked, round)
                && (status == RequestStatus::NotAddressed || (is_sent && status == RequestStatus::Sent))
        })
        .collect())
}

/// The earlier requests the round answers for, whatever became of them.
pub async fn followed_in(round: &ReviewRound) -> laravel::Result<Vec<Asked>> {
    let mut requests = all(round.review_id).await?;
    requests.retain(|asked| is_followed(asked, round));

    Ok(requests)
}

/// The requests made in the round and the ones it answers for, whatever became of them.
pub async fn around(round: &ReviewRound) -> laravel::Result<Vec<Asked>> {
    let mut requests = all(round.review_id).await?;
    requests.retain(|asked| asked.round.id == round.id || is_followed(asked, round));

    Ok(requests)
}

/// Whether the agent still owes something in the review.
pub async fn has_outstanding(review_id: u64) -> laravel::Result<bool> {
    Ok(all(review_id)
        .await?
        .iter()
        .any(|asked| asked.request.status.is_outstanding()))
}

/// Leaves what the agent still owes to be checked in the round that just opened.
pub async fn follow(review_id: u64, round: &ReviewRound) -> laravel::Result<()> {
    let ids: Vec<u64> = all(review_id)
        .await?
        .iter()
        .filter(|asked| asked.request.status.is_outstanding())
        .map(|asked| asked.request.id)
        .collect();

    update!(ChangeRequest::query().filter(ChangeRequest::id.is_in(&ids)) {
        status: RequestStatus::Sent,
        evaluated_in_round_id: round.id,
        evaluation: None::<Evaluation>,
    })
    .await?;

    Ok(())
}

/// Starts checking the earlier requests of a round whose script is ready, when it has any.
pub async fn start(round_id: u64, model: &str) -> laravel::Result<()> {
    let round = ReviewRound::find_or_fail(round_id).await?;

    if round.evaluation_status.is_none() {
        return Ok(());
    }

    request(round, model).await
}

/// Starts checking the round's earlier requests in the background with `model`.
pub async fn request(mut round: ReviewRound, model: &str) -> laravel::Result<()> {
    update!(round {
        evaluation_status: EvaluationStatus::Generating,
        evaluation_error: None::<String>,
    })
    .await?;

    EvaluateRequests {
        round,
        model: model.to_owned(),
    }
    .dispatch()
    .await?;

    Ok(())
}

/// Asks the agent whether the round has what was asked for, and saves its opinion on each request, or why there is
/// none.
pub async fn evaluate(mut round: ReviewRound, model: &str) -> laravel::Result<()> {
    if let Err(error) = generate(&round, model).await {
        tracing::warn!(round = round.id, %error, "the requests could not be evaluated");

        let message = match error.downcast_ref::<AgentFailed>() {
            Some(failure) => failure.message.clone(),
            None => format!("Não foi possível avaliar os pedidos: {error}"),
        };

        return fail(round, message).await;
    }

    update!(round {
        evaluation_status: EvaluationStatus::Ready,
        evaluation_error: None::<String>,
    })
    .await?;

    Ok(())
}

/// Records why the round's earlier requests could not be checked.
pub async fn fail(mut round: ReviewRound, message: impl Into<String>) -> laravel::Result<()> {
    update!(round {
        evaluation_status: EvaluationStatus::Failed,
        evaluation_error: message.into(),
    })
    .await?;

    Ok(())
}

async fn generate(round: &ReviewRound, model: &str) -> laravel::Result<()> {
    let review = Review::find_or_fail(round.review_id).await?;
    let repository = Repository::find_or_fail(review.repository_id).await?;
    let steps = round.steps().order_by(Step::position).get().await?;

    // What the reviewer already settled stays as they left it...
    let mut requests = followed_in(round).await?;
    requests.retain(|asked| !is_settled(&asked.request));

    if requests.is_empty() {
        return Ok(());
    }

    let batch = last_batch(&review, round).await?;
    let task = Task::new(
        prompt::prompt(round, &requests, &steps, batch.as_ref()),
        &repository.path,
        Permissions::ReadOnly,
    )
    .model(model)
    .output_schema(prompt::output_schema())
    // It starts on its own, so what the reviewer asks meanwhile never waits for it...
    .in_background(true);

    let outcome = agents::run(
        &ClaudeCode::configured(),
        RunPurpose::EvaluateRequests,
        Some(review.id),
        task,
        |_| {},
    )
    .await?;

    let evaluations = outcome
        .structured_output
        .and_then(|output| prompt::evaluations(output, requests.len(), &steps, model))
        .ok_or_else(|| AgentFailed {
            run_id: outcome.run.id,
            message: "O agente não devolveu a avaliação de todos os pedidos no formato pedido.".to_owned(),
        })?;

    for (asked, evaluation) in requests.into_iter().zip(evaluations) {
        let mut request = asked.request;

        update!(request {
            status: evaluation.status(),
            evaluation: Some(evaluation),
        })
        .await?;
    }

    Ok(())
}

/// Every request of the review, the earliest round first, in script order.
async fn all(review_id: u64) -> laravel::Result<Vec<Asked>> {
    let rounds = rounds::summaries(review_id).await?;
    let ids: Vec<u64> = rounds.iter().map(|round| round.id).collect();

    let requests = ChangeRequest::query()
        .has_where(ChangeRequest::step, Step::round_id.is_in(&ids))
        .get()
        .await?;
    let ids: Vec<u64> = requests.iter().map(|request| request.step_id).collect();
    let steps = Step::query().filter(Step::id.is_in(&ids)).get().await?;

    let mut asked: Vec<Asked> = requests
        .into_iter()
        .filter_map(|request| {
            let step = steps.iter().find(|step| step.id == request.step_id)?.clone();
            let round = rounds.iter().find(|round| round.id == step.round_id)?.clone();

            Some(Asked { request, step, round })
        })
        .collect();

    asked.sort_by_key(|asked| (asked.round.number, asked.step.position));

    Ok(asked)
}

/// Whether the request comes from before the round and was still owed when it opened. Rounds only open in order, so
/// their ids tell which came first.
fn is_followed(asked: &Asked, round: &ReviewRound) -> bool {
    asked.round.id < round.id
        && asked
            .request
            .evaluated_in_round_id
            .is_some_and(|evaluated| evaluated >= round.id)
}

/// Whether the reviewer said what became of the request, instead of the AI.
fn is_settled(request: &ChangeRequest) -> bool {
    request.status != RequestStatus::Sent
        && request
            .evaluation
            .as_ref()
            .is_none_or(|evaluation| evaluation.status() != request.status)
}

/// The batch the round came from, when the panel recorded one.
async fn last_batch(review: &Review, round: &ReviewRound) -> laravel::Result<Option<Delivery>> {
    Delivery::query()
        .has_where(
            Delivery::round,
            ReviewRound::review_id.eq(review.id) & ReviewRound::id.lt(round.id),
        )
        .filter(Delivery::kind.eq(DeliveryKind::Batch))
        .order_by(Delivery::id.desc())
        .first()
        .await
}
