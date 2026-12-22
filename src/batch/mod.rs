//! The end of a round: its requests go to the agent's own session as one batch, the only work of the panel that may edit
//! the reviewed code.

mod prompt;

pub use prompt::place;

use std::path::{Path, PathBuf};
use std::time::Duration;

use laravel::db;
use laravel::model::{create, update};
use laravel::validation::invalid;
use serde::Serialize;

use crate::actions::rounds;
use crate::agents::{self, AgentFailed, ClaudeCode, Draft, Permissions, Progress, Task};
use crate::config::agents::Agents;
use crate::git;
use crate::jobs::Deliver;
use crate::models::{
    ChangeRequest, Decision, Delivery, DeliveryKind, DeliveryStatus, Repository, RequestStatus, Review, ReviewRound,
    ReviewStatus, RoundStatus, RunPurpose, Source, Step,
};
use crate::requests::{self, Asked};

/// How often what the agent does is saved. A batch takes minutes and does a lot, so less often than a chat.
const SAVE_EVERY: Duration = Duration::from_secs(1);

/// Where the agent would work on the batch: the folder that has the reviewed branch checked out.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Destination {
    pub branch: String,
    /// None when the branch isn't checked out in the repository's folder nor in a worktree of it.
    pub folder: Option<PathBuf>,
    /// What the repository's own folder has checked out, to say why there is no folder.
    pub current_branch: Option<String>,
    /// The folder's files with uncommitted changes, as they are now.
    pub uncommitted_files: Vec<String>,
}

impl Destination {
    /// None in a review of a patch, as nobody knows which branch it goes in: the reviewer takes the batch to the agent.
    pub async fn of(review: &Review, repository: &Repository) -> Option<Self> {
        let root = Path::new(&repository.path);
        let Source::Branches { head, .. } = &review.source else {
            return None;
        };
        let branch = git::checkout_name(root, head);
        let folder = git::checkout_of(root, &branch);

        let uncommitted_files = match &folder {
            Some(folder) => git::uncommitted_files(folder).await.unwrap_or_else(|error| {
                tracing::warn!(%error, folder = %folder.display(), "the uncommitted files could not be read");

                Vec::new()
            }),
            None => Vec::new(),
        };

        Some(Self {
            current_branch: git::current_branch(root),
            branch,
            folder,
            uncommitted_files,
        })
    }
}

/// The text of the batch, for the reviewer to edit before it goes.
pub fn compose(round: &ReviewRound, requests: &[Asked], destination: Option<&Destination>) -> String {
    prompt::batch(round, requests, destination)
}

/// Sends the batch to the agent's session, in the background, and closes the round to further decisions. With `by_hand`,
/// the reviewer takes the text to the agent themselves, and the panel only records it.
pub async fn send(
    review: &Review,
    round: ReviewRound,
    body: &str,
    model: Option<&str>,
    by_hand: bool,
) -> laravel::Result<()> {
    let repository = Repository::find_or_fail(review.repository_id).await?;
    let destination = Destination::of(review, &repository).await;

    if !by_hand {
        check(review, destination.as_ref())?;
    }

    refuse_undecided(&round).await?;

    let requests = requests::of_batch(&round).await?;

    if requests.is_empty() {
        invalid!(batch => "Esta rodada não tem pedidos para enviar.");
    }

    let uncommitted_before = uncommitted_before(&round, destination).await?;

    let delivery = db::transaction(async |_| {
        // Two clicks at once would send it twice, so only one of them gets to take the round...
        let taken = update!(ReviewRound::query()
            .filter(ReviewRound::id.eq(round.id))
            .filter(ReviewRound::status.eq(round.status)) {
            status: RoundStatus::BatchSent,
        })
        .await?;

        if taken == 0 {
            laravel::abort!(409, "Esta rodada já foi fechada.");
        }

        if is_with_agent(&round).await? {
            laravel::abort!(409, "O agente ainda está trabalhando nesta rodada.");
        }

        if by_hand {
            mark_sent(&requests).await?;
        }

        create!(Delivery {
            round: &round,
            kind: DeliveryKind::Batch,
            body,
            model,
            status: if by_hand {
                DeliveryStatus::ByHand
            } else {
                DeliveryStatus::Sending
            },
            uncommitted_before: uncommitted_before.clone(),
        })
        .await
    })
    .await?;

    if !by_hand {
        Deliver { delivery }.dispatch().await?;
    }

    Ok(())
}

/// Asks the agent, in the same session, to commit what it left uncommitted.
pub async fn ask_to_commit(review: &Review, round: &ReviewRound) -> laravel::Result<()> {
    let repository = Repository::find_or_fail(review.repository_id).await?;
    let destination = Destination::of(review, &repository).await;

    let destination = check(review, destination.as_ref())?;

    if destination.uncommitted_files.is_empty() {
        invalid!(batch => "Não há mais alterações sem commit.");
    }

    let Some(last) = last_delivery(round).await? else {
        laravel::abort!(409, "O lote desta rodada ainda não foi enviado.");
    };

    let body = prompt::commit(destination, &last.uncommitted_before);
    let delivery = create!(Delivery {
        round,
        kind: DeliveryKind::Commit,
        body,
        model: last.model,
        uncommitted_before: last.uncommitted_before,
    })
    .await?;

    Deliver { delivery }.dispatch().await?;

    Ok(())
}

/// Completes the review from its latest round, once the agent owes nothing. After a batch, that takes the reviewer
/// giving up on what it didn't do.
pub async fn complete(mut review: Review, mut round: ReviewRound) -> laravel::Result<()> {
    refuse_undecided(&round).await?;

    if requests::has_outstanding(review.id).await? {
        invalid!(batch => "Ainda há pedidos que o agente não atendeu: envie o lote ou dispense-os para concluir a revisão.");
    }

    if round.status == RoundStatus::BatchSent {
        let repository = Repository::find_or_fail(review.repository_id).await?;

        if rounds::has_news(&review, &repository, &round) {
            invalid!(batch => "A branch tem commits que você ainda não revisou: abra a próxima rodada.");
        }
    }

    db::transaction(async |_| {
        if round.status == RoundStatus::InReview {
            update!(round {
                status: RoundStatus::Closed
            })
            .await?;
        }

        update!(review {
            status: ReviewStatus::Completed
        })
        .await?;

        Ok(())
    })
    .await
}

/// Whether the agent is working on something the round handed to it.
pub async fn is_with_agent(round: &ReviewRound) -> laravel::Result<bool> {
    round
        .deliveries()
        .filter(Delivery::status.eq(DeliveryStatus::Sending))
        .exists()
        .await
}

/// Hands the delivery to the agent and follows its work to the end, or records why it did not finish. What the agent
/// committed goes to a new round right away, unless it left something uncommitted, which that round would miss.
pub async fn deliver(delivery: Delivery) -> laravel::Result<()> {
    if let Err(error) = apply(delivery.clone()).await {
        tracing::warn!(delivery = delivery.id, %error, "the agent did not finish the delivery");

        let reason = match error.downcast_ref::<AgentFailed>() {
            Some(failure) => failure.message.clone(),
            None => format!("O agente não pôde começar: {error}."),
        };

        return fail(delivery, reason).await;
    }

    // The agent's work is done either way, and the reviewer can still open the round...
    if let Err(error) = open_next_round(&delivery).await {
        tracing::error!(delivery = delivery.id, %error, "the next round could not be opened");
    }

    Ok(())
}

async fn open_next_round(delivery: &Delivery) -> laravel::Result<()> {
    let round = ReviewRound::find_or_fail(delivery.round_id).await?;
    let review = Review::find_or_fail(round.review_id).await?;
    let repository = Repository::find_or_fail(review.repository_id).await?;
    let destination = Destination::of(&review, &repository).await;

    let has_leftovers = destination
        .iter()
        .flat_map(|destination| &destination.uncommitted_files)
        .any(|file| !delivery.uncommitted_before.contains(file));

    if !has_leftovers {
        rounds::open_next(&review, &round).await?;
    }

    Ok(())
}

/// Records why the agent did not finish, keeping what it had already done.
pub async fn fail(mut delivery: Delivery, reason: impl Into<String>) -> laravel::Result<()> {
    update!(delivery {
        status: DeliveryStatus::Failed,
        error: reason.into(),
    })
    .await?;

    Ok(())
}

async fn apply(mut delivery: Delivery) -> laravel::Result<()> {
    let round = ReviewRound::find_or_fail(delivery.round_id).await?;
    let mut review = Review::find_or_fail(round.review_id).await?;
    let repository = Repository::find_or_fail(review.repository_id).await?;
    let destination = Destination::of(&review, &repository)
        .await
        .ok_or_else(|| laravel::Error::msg("the review has no branch to work on"))?;

    // The branch may have been switched since the reviewer sent it, while it waited for its turn...
    let Some(folder) = destination.folder else {
        return Err(laravel::Error::msg(format!(
            "a branch {} não está mais em checkout",
            destination.branch
        )));
    };
    let session_id = review
        .agent_session_id
        .clone()
        .ok_or_else(|| laravel::Error::msg("the review has no session to resume"))?;

    let mut task = Task::new(&delivery.body, folder, Permissions::Edit)
        .resume(&session_id)
        .timeout(laravel::config().section::<Agents>().batch_timeout);

    if let Some(model) = &delivery.model {
        task = task.model(model);
    }

    let (outcome, progress) = agents::run_into(
        &ClaudeCode::configured(),
        RunPurpose::ApplyBatch,
        review.id,
        task,
        &mut delivery.clone(),
        SAVE_EVERY,
    )
    .await?;

    // Once the agent starts, the requests are in its session, even if it doesn't get to the end...
    if let Some(resumed) = &progress.session_id {
        if delivery.kind == DeliveryKind::Batch {
            mark_sent(&requests::of_batch(&round).await?).await?;
        }

        if *resumed != session_id {
            update!(review {
                agent_session_id: resumed.clone()
            })
            .await?;
        }
    }

    update!(delivery {
        content: progress.content_or(outcome?.text),
        events: progress.events,
        status: DeliveryStatus::Done,
    })
    .await?;

    Ok(())
}

impl Draft for Delivery {
    async fn save(&mut self, progress: &Progress) -> laravel::Result<()> {
        update!(self {
            content: &progress.content,
            events: &progress.events,
        })
        .await?;

        Ok(())
    }
}

/// The agent needs a session to resume and the reviewed branch in a folder, as it commits to whatever is checked out.
fn check<'a>(review: &Review, destination: Option<&'a Destination>) -> laravel::Result<&'a Destination> {
    let Some(destination) = destination else {
        invalid!(batch => "Um patch não diz em que branch o agente deve trabalhar. Copie o lote e leve-o ao agente.");
    };

    if review.agent_session_id.is_none() {
        invalid!(batch => "Esta revisão não tem uma sessão do agente para retomar. Copie o lote e leve-o ao agente.");
    }

    if destination.folder.is_none() {
        invalid!(batch => format!(
            "A branch {} não está em checkout no repositório. Troque para ela antes de enviar.",
            destination.branch
        ));
    }

    Ok(destination)
}

/// Every step needs a decision before the round closes, and a doubt is a decision still to make. So does every request
/// of the earlier rounds, which goes in the batch or not depending on whether it was met.
async fn refuse_undecided(round: &ReviewRound) -> laravel::Result<()> {
    let undecided = round
        .steps()
        .filter(Step::decision.is_in([Decision::Pending, Decision::Doubt]))
        .exists()
        .await?;

    if undecided {
        invalid!(batch => "Ainda há passos pendentes ou com dúvida. Decida sobre eles para fechar a rodada.");
    }

    // Once the batch goes out, they are with the agent again...
    if round.status == RoundStatus::InReview {
        let followed = requests::followed_in(round).await?;

        if followed.iter().any(|asked| asked.request.status == RequestStatus::Sent) {
            invalid!(batch => "Ainda há pedidos da rodada anterior sem avaliação. Avalie-os para fechar a rodada.");
        }
    }

    Ok(())
}

/// What was uncommitted before the agent touched anything: sending the batch again must not blame the reviewer for what
/// the first attempt left behind.
async fn uncommitted_before(round: &ReviewRound, destination: Option<Destination>) -> laravel::Result<Vec<String>> {
    let first = round
        .deliveries()
        .filter(Delivery::status.ne(DeliveryStatus::ByHand))
        .order_by(Delivery::id)
        .first()
        .await?;

    Ok(match first {
        Some(first) => first.uncommitted_before.to_vec(),
        None => destination.map_or_else(Vec::new, |destination| destination.uncommitted_files),
    })
}

async fn last_delivery(round: &ReviewRound) -> laravel::Result<Option<Delivery>> {
    round.deliveries().order_by(Delivery::id.desc()).first().await
}

async fn mark_sent(requests: &[Asked]) -> laravel::Result<()> {
    let ids: Vec<u64> = requests.iter().map(|asked| asked.request.id).collect();

    update!(ChangeRequest::query().filter(ChangeRequest::id.is_in(&ids)) {
        status: RequestStatus::Sent,
    })
    .await?;

    Ok(())
}
