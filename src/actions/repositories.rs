use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use laravel::db::{self, col};
use laravel::task;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;

use crate::git::{LocalRepository, OpenError};
use crate::models::{Decision, Repository, ReviewStatus, RoundStatus};

/// A repository on the home page, with how far its reviews are.
#[derive(Serialize)]
pub struct Overview {
    #[serde(flatten)]
    pub repository: Repository,
    /// The branch checked out in its folder, unless `HEAD` is detached.
    pub current_branch: Option<String>,
    /// False when its folder can't be read, such as one that moved.
    pub readable: bool,
    #[serde(flatten)]
    pub reviews: Tally,
}

/// What a repository's reviews add up to, counting only the latest round of each.
#[derive(Default, Serialize)]
pub struct Tally {
    pub open: u64,
    pub completed: u64,
    /// The steps with any decision, in the rounds in review.
    pub decided: u64,
    pub steps: u64,
    /// How long the steps left to decide should take, from their own estimates.
    pub seconds_left: u64,
    pub analyzing: u64,
    /// In review, with every step decided.
    pub to_close: u64,
    pub batch_sent: u64,
    pub failed: u64,
    /// When something last happened in a review; none without reviews.
    pub last_activity_at: Option<Timestamp>,
}

/// The latest round of a review, counted in the database because a round's diffs can be large.
#[derive(db::FromRow)]
struct LatestRound {
    review_id: u64,
    repository_id: u64,
    review_status: ReviewStatus,
    review_updated_at: Timestamp,
    /// None in a review without rounds, as the rest of what comes from the round.
    round_status: Option<RoundStatus>,
    round_updated_at: Option<Timestamp>,
    step_updated_at: Option<Timestamp>,
    decided: u64,
    steps: u64,
    seconds_left: u64,
}

/// Every repository with how far its reviews are, the ones with the latest activity first.
pub async fn overviews() -> laravel::Result<Vec<Overview>> {
    let repositories = Repository::query()
        .order_by(Repository::name)
        .order_by(Repository::id)
        .get()
        .await?;
    let mut tallies = tallies().await?;

    let paths: Vec<PathBuf> = repositories
        .iter()
        .map(|repository| PathBuf::from(&repository.path))
        .collect();
    let folders = task::spawn_blocking(move || {
        paths
            .iter()
            .map(|path| LocalRepository::open(path).ok())
            .collect::<Vec<_>>()
    })
    .await?;

    let mut overviews: Vec<Overview> = repositories
        .into_iter()
        .zip(folders)
        .map(|(repository, folder)| Overview {
            reviews: tallies.remove(&repository.id).unwrap_or_default(),
            readable: folder.is_some(),
            current_branch: folder.and_then(|folder| folder.current_branch),
            repository,
        })
        .collect();

    // One that was just registered has no reviews yet, and is what the reviewer is about to open...
    overviews.sort_by_key(|overview| {
        Reverse(
            overview
                .reviews
                .last_activity_at
                .unwrap_or(overview.repository.created_at),
        )
    });

    Ok(overviews)
}

/// By the repository's id.
async fn tallies() -> laravel::Result<HashMap<u64, Tally>> {
    let pending = Decision::Pending;

    let rounds: Vec<LatestRound> = db::table("reviews as v")
        .left_join("review_rounds as r", col("r.review_id").eq(col("v.id")))
        // Only a round in review has steps to decide, so the others' are never read...
        .left_join(
            "steps as s",
            col("s.round_id").eq(col("r.id")) & col("r.status").eq(RoundStatus::InReview),
        )
        .select((
            col("v.id").alias("review_id"),
            "v.repository_id",
            col("v.status").alias("review_status"),
            col("v.updated_at").alias("review_updated_at"),
            col("r.status").alias("round_status"),
            col("r.updated_at").alias("round_updated_at"),
            col("s.updated_at").max().alias("step_updated_at"),
            db::raw!("count(case when s.decision <> {pending} then 1 end)").alias("decided"),
            col("s.id").count().alias("steps"),
            db::raw!("coalesce(sum(case when s.decision = {pending} then s.estimated_seconds end), 0)")
                .alias("seconds_left"),
        ))
        .group_by([
            "v.id",
            "v.repository_id",
            "v.status",
            "v.updated_at",
            "r.id",
            "r.status",
            "r.updated_at",
            "r.number",
        ])
        .order_by("r.number")
        .get()
        .await?;

    // In order of number, so the latest round of each review is the one that stays...
    let latest: HashMap<u64, LatestRound> = rounds.into_iter().map(|round| (round.review_id, round)).collect();
    let mut tallies: HashMap<u64, Tally> = HashMap::new();

    for round in latest.into_values() {
        tallies.entry(round.repository_id).or_default().add(&round);
    }

    Ok(tallies)
}

impl Tally {
    fn add(&mut self, round: &LatestRound) {
        let touched = [round.round_updated_at, round.step_updated_at]
            .into_iter()
            .flatten()
            .fold(round.review_updated_at, Timestamp::max);
        self.last_activity_at = self.last_activity_at.max(Some(touched));

        if round.review_status == ReviewStatus::Completed {
            self.completed += 1;

            return;
        }

        self.open += 1;

        match round.round_status {
            Some(RoundStatus::Analyzing) => self.analyzing += 1,
            Some(RoundStatus::InReview) => {
                self.decided += round.decided;
                self.steps += round.steps;
                self.seconds_left += round.seconds_left;
                self.to_close += u64::from(round.decided == round.steps);
            }
            Some(RoundStatus::BatchSent) => self.batch_sent += 1,
            Some(RoundStatus::Failed) => self.failed += 1,
            Some(RoundStatus::Closed) | None => {}
        }
    }
}

/// Opens the repository at `path` for registering, rejecting it as a `path` validation error when the
/// folder isn't a repository's root or another registered repository already uses it.
pub async fn locate(path: &str, registered: Option<&Repository>) -> laravel::Result<LocalRepository> {
    let local = match LocalRepository::open(Path::new(path)) {
        Ok(local) => local,
        Err(error) => invalid!(path => describe(&error)),
    };

    let mut taken = Repository::query().filter(Repository::path.eq(local.root.display().to_string()));

    if let Some(repository) = registered {
        taken = taken.filter(Repository::id.ne(repository.id));
    }

    if taken.exists().await? {
        invalid!(path => "Este repositório já está cadastrado.");
    }

    Ok(local)
}

fn describe(error: &OpenError) -> String {
    match error {
        OpenError::Relative => "O caminho precisa ser absoluto, como /home/você/projeto.".to_owned(),
        OpenError::Missing => "Esta pasta não existe.".to_owned(),
        OpenError::NotDirectory => "Este caminho não é uma pasta.".to_owned(),
        OpenError::NotRepository => "Esta pasta não é um repositório git.".to_owned(),
        OpenError::Nested(root) => format!(
            "Esta pasta fica dentro do repositório em {}. Informe a raiz do repositório.",
            root.display()
        ),
        OpenError::Bare => "Este repositório não tem working tree (é um repositório bare).".to_owned(),
        OpenError::Unreadable(_) => "Não foi possível ler este repositório.".to_owned(),
    }
}
