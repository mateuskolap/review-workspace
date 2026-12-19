use std::path::Path;

use laravel::model::create;
use laravel::validation::invalid;

use crate::git::{Snapshot, SnapshotError};
use crate::jobs::AnalyzeRound;
use crate::models::{Repository, Review, ReviewRound, RoundStatus, Source, SourceType};

/// Opens a review of what `head` changed since it diverged from `base`, with round 1 holding the snapshot of
/// that change, which a job then analyzes into steps. Branches that can't be compared, or that already have a review
/// in this repository, are rejected as validation errors on `base` or `head`.
pub async fn open(repository: &Repository, base: &str, head: &str) -> laravel::Result<Review> {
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

    let review = create!(Review {
        repository,
        source_type: SourceType::Branches,
        source,
        rounds: [ReviewRound {
            number: 1u32,
            base_ref: snapshot.base_ref,
            head_ref: snapshot.head_ref,
            diff_snapshot: snapshot.diff,
            uncommitted_files: snapshot.uncommitted_files,
            status: RoundStatus::Analyzing,
        }],
    })
    .await?;

    let round = review.rounds().first_or_fail().await?;
    AnalyzeRound { round }.dispatch().await?;

    Ok(review)
}
