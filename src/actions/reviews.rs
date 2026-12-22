use std::collections::HashMap;
use std::path::Path;

use laravel::db::{self, col};
use laravel::model::create;
use laravel::task;
use laravel::validation::invalid;
use serde::Serialize;

use crate::git::patch::Patch;
use crate::git::{Change, Snapshot, SnapshotError};
use crate::jobs::AnalyzeRound;
use crate::models::{
    AdherenceStatus, Conversation, Decision, Delivery, DeliveryStatus, Message, MessageStatus, Repository, Review,
    ReviewRound, ReviewedAgent, RoundStatus, Source, SourceType,
};
use crate::sessions::{self, Import};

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

    let change = Change::between_commits(Path::new(&repository.path), &snapshot.base_ref, &snapshot.head_ref).await?;
    let session = import(repository, session_id, Some((base, head)), change).await?;

    let review = create!(Review {
        repository,
        source_type: SourceType::Branches,
        source,
        agent: session.as_ref().map(|_| ReviewedAgent::ClaudeCode),
        agent_session_id: session.as_ref().map(|session| session.session_id.clone()),
        session_match_reason: session.as_ref().map(|session| session.reason.clone()),
        // It waits for the script, and the page shows both on their way from the start...
        rounds: [ReviewRound {
            number: 1u32,
            base_ref: snapshot.base_ref,
            head_ref: snapshot.head_ref,
            diff_snapshot: snapshot.diff,
            uncommitted_files: snapshot.uncommitted_files,
            status: RoundStatus::Analyzing,
            adherence_status: session.is_some().then_some(AdherenceStatus::Generating),
        }],
        intent: session.map(|session| session.intent),
        model,
    })
    .await?;

    analyze_first_round(review, model).await
}

/// Opens a review of a patch, called `name`, which goes into the repository. It works like the one of two branches, from
/// what the patch shows alone: the repository only gives its conventions and the agent's sessions.
pub async fn open_patch(
    repository: &Repository,
    text: &str,
    name: &str,
    session_id: Option<&str>,
    model: &str,
) -> laravel::Result<Review> {
    let patch = read_patch(text).await?;

    if let Some(review) = review_of(repository, patch.diff()).await? {
        invalid!(patch => format!("Este patch já está na revisão “{review}” deste repositório."));
    }

    let session = import(repository, session_id, None, Change::in_patch(&patch)).await?;
    let source = Source::Patch { name: name.to_owned() };

    let review = create!(Review {
        repository,
        source_type: SourceType::Patch,
        source,
        agent: session.as_ref().map(|_| ReviewedAgent::ClaudeCode),
        agent_session_id: session.as_ref().map(|session| session.session_id.clone()),
        session_match_reason: session.as_ref().map(|session| session.reason.clone()),
        rounds: [ReviewRound {
            number: 1u32,
            diff_snapshot: patch.diff(),
            patch: text,
            status: RoundStatus::Analyzing,
            // As above, the page shows it on its way from the start...
            adherence_status: session.is_some().then_some(AdherenceStatus::Generating),
        }],
        intent: session.map(|session| session.intent),
        model,
    })
    .await?;

    analyze_first_round(review, model).await
}

/// Reads the patch the reviewer brought, or refuses a text without any change to a file.
pub async fn read_patch(text: &str) -> laravel::Result<Patch> {
    let text = text.to_owned();

    match task::spawn_blocking(move || Patch::read(&text)).await? {
        Some(patch) => Ok(patch),
        None => {
            invalid!(patch => "Nenhuma mudança encontrada. O patch deve vir do git format-patch, do git diff ou do diff -u.")
        }
    }
}

/// The name of the repository's review that already has this patch, in any of its rounds.
async fn review_of(repository: &Repository, diff: String) -> laravel::Result<Option<String>> {
    let reviews = Review::query()
        .filter(Review::repository_id.eq(repository.id))
        .filter(Review::source_type.eq(SourceType::Patch))
        .with(Review::rounds)
        .get()
        .await?;

    // The e-mail around a patch may differ, and what it changes tells whether it is the same...
    task::spawn_blocking(move || {
        reviews
            .iter()
            .find(|review| {
                review.rounds.iter().any(|round| {
                    let patch = round.patch.as_deref().and_then(Patch::read);

                    patch.is_some_and(|patch| patch.diff() == diff)
                })
            })
            .and_then(|review| match &review.source {
                Source::Patch { name } => Some(name.clone()),
                Source::Branches { .. } => None,
            })
    })
    .await
    .map_err(Into::into)
}

/// What was asked for in the session, when the reviewer picked one.
async fn import(
    repository: &Repository,
    session_id: Option<&str>,
    branches: Option<(&str, &str)>,
    change: Change,
) -> laravel::Result<Option<Import>> {
    let Some(session_id) = session_id else {
        return Ok(None);
    };

    match sessions::import(repository, session_id, branches, change).await? {
        Some(session) => Ok(Some(session)),
        None => invalid!(session_id => "Esta sessão não foi encontrada. Escolha outra ou siga sem sessão."),
    }
}

async fn analyze_first_round(review: Review, model: &str) -> laravel::Result<Review> {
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
