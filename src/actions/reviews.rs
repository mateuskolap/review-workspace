use std::collections::HashMap;
use std::path::Path;

use laravel::db::{self, col};
use laravel::model::create;
use laravel::validation::invalid;
use serde::Serialize;

use crate::git::{Change, Snapshot, SnapshotError};
use crate::jobs::AnalyzeRound;
use crate::models::{
    AdherenceStatus, Conversation, Decision, Delivery, DeliveryStatus, Message, MessageStatus, Repository, Review,
    ReviewRound, ReviewedAgent, RoundStatus, Source, SourceType,
};
use crate::sessions;

/// Opens a review of what `head` changed since it diverged from `base`, with round 1 holding the snapshot of
/// that change, which a job then analyzes into steps. Branches that can't be compared, or that already have a review
/// in this repository, are rejected as validation errors on `base` or `head`. With `session_id`, what was asked in that
/// session of the agent is imported as the intent of the change. `model` compares the change with that intent, once there are steps.
pub async fn open(
    repository: &Repository,
    base: &str,
    head: &str,
    session_id: Option<&str>,
    model: &str,
) -> laravel::Result<Review> {
    if base == head {
        invalid!(head => "Escolha uma branch de origem diferente da base.");
    }

    let source = Source::Branches {
        base: base.to_owned(),
        head: head.to_owned(),
    };

    // The source is a JSON column, so the duplicate check compares in Rust; a repository has few reviews.
    let reviews = Review::query()
        .filter(Review::repository_id.eq(repository.id))
        .get()
        .await?;

    if reviews.iter().any(|review| review.source == source) {
        invalid!(head => format!("Já existe uma revisão de {head} em relação a {base} neste repositório."));
    }

    let snapshot = match Snapshot::take(Path::new(&repository.path), base, head).await {
        Ok(snapshot) => snapshot,
        Err(SnapshotError::UnknownBranch(branch)) if branch == base => {
            invalid!(base => format!("A branch {branch} não existe neste repositório."))
        }
        Err(SnapshotError::UnknownBranch(branch)) => {
            invalid!(head => format!("A branch {branch} não existe neste repositório."))
        }
        Err(SnapshotError::Unrelated) => {
            invalid!(head => format!("As branches {head} e {base} não têm histórico em comum."))
        }
        Err(SnapshotError::Empty) => {
            invalid!(head => format!("A branch {head} não tem alterações em relação a {base}."))
        }
        Err(SnapshotError::Unreadable(error)) => {
            tracing::warn!(%error, path = %repository.path, "the repository could not be snapshotted");

            invalid!(repository_id => format!(
                "Não foi possível ler o repositório em {}. Confira se a pasta ainda existe.",
                repository.path
            ))
        }
    };

    let session = match session_id {
        Some(session_id) => {
            let change =
                Change::between_commits(Path::new(&repository.path), &snapshot.base_ref, &snapshot.head_ref).await?;

            match sessions::import(repository, session_id, base, head, change).await? {
                Some(session) => Some(session),
                None => invalid!(session_id => "Esta sessão não foi encontrada. Escolha outra ou siga sem sessão."),
            }
        }
        None => None,
    };

    // It waits for the script, and the page shows both on their way from the start...
    let adherence_status = session.is_some().then_some(AdherenceStatus::Generating);
    let review = create!(Review {
        repository,
        source_type: SourceType::Branches,
        source,
        agent: session.as_ref().map(|_| ReviewedAgent::ClaudeCode),
        agent_session_id: session.as_ref().map(|session| session.session_id.clone()),
        session_match_reason: session.as_ref().map(|session| session.reason.clone()),
        intent: session.map(|session| session.intent),
        model,
        rounds: [ReviewRound {
            number: 1u32,
            base_ref: snapshot.base_ref,
            head_ref: snapshot.head_ref,
            diff_snapshot: snapshot.diff,
            uncommitted_files: snapshot.uncommitted_files,
            status: RoundStatus::Analyzing,
            adherence_status,
        }],
    })
    .await?;

    let round = review.rounds().first_or_fail().await?;
    AnalyzeRound {
        round,
        model: model.to_owned(),
    }
    .dispatch()
    .await?;

    Ok(review)
}

/// Deletes a review with its rounds, steps, requests, chats, and runs of the agent, which go along in the database.
/// It is refused while a job works on the review, so the job is never left writing to what is gone. The adherence, which
/// starts on its own, and the explanations don't hold it: what they bring is dropped once the review is gone.
pub async fn delete(review: Review) -> laravel::Result<()> {
    if is_in_progress(&review).await? {
        invalid!(review => "A revisão está sendo analisada, a IA ainda está respondendo nela ou o agente está aplicando o lote. Espere terminar para excluir.");
    }

    review.delete().await?;

    Ok(())
}

/// Whether a round is being analyzed into steps, the agent has its batch, or the AI is answering in a chat.
async fn is_in_progress(review: &Review) -> laravel::Result<bool> {
    let is_being_analyzed = review
        .rounds()
        .filter(ReviewRound::status.eq(RoundStatus::Analyzing))
        .exists()
        .await?;
    let is_with_agent = review
        .rounds()
        .has_where(ReviewRound::deliveries, Delivery::status.eq(DeliveryStatus::Sending))
        .exists()
        .await?;

    if is_being_analyzed || is_with_agent {
        return Ok(true);
    }

    Conversation::query()
        .filter(Conversation::review_id.eq(review.id))
        .has_where(Conversation::messages, Message::status.eq(MessageStatus::Generating))
        .exists()
        .await
}

/// How far the reviewer is in a review's latest round.
#[derive(db::FromRow, Serialize)]
pub struct Progress {
    #[serde(skip)]
    review_id: u64,
    status: RoundStatus,
    /// The steps with any decision, which is every step that is not pending.
    decided: u64,
    steps: u64,
}

/// The progress of each review, by its id, counted in the database because a round's diffs can be large.
pub async fn progress(reviews: &[Review]) -> laravel::Result<HashMap<u64, Progress>> {
    let ids: Vec<u64> = reviews.iter().map(|review| review.id).collect();
    let pending = Decision::Pending;

    let rounds = db::table("review_rounds as r")
        .left_join("steps as s", col("s.round_id").eq(col("r.id")))
        .filter(col("r.review_id").is_in(&ids))
        .select((
            "r.review_id",
            "r.status",
            db::raw!("count(case when s.decision <> {pending} then 1 end)").alias("decided"),
            col("s.id").count().alias("steps"),
        ))
        .group_by(["r.id", "r.review_id", "r.status", "r.number"])
        .order_by("r.number")
        .get::<Progress>()
        .await?;

    // In order of number, so the latest round of each review is the one that stays...
    Ok(rounds.into_iter().map(|round| (round.review_id, round)).collect())
}
