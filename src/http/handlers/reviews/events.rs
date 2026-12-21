use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::http::sse::EventStream;
use laravel::prelude::*;
use laravel::task;
use serde::Serialize;

use crate::models::{ExplanationStatus, Review, RoundStatus};

/// Something that changed in a review, for the pages showing it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ReviewEvent {
    /// A round's status changed, such as when its analysis ended.
    Round { round_id: u64, status: RoundStatus },
    /// A step's explanation started, ended, or failed.
    Explanation {
        step_id: u64,
        status: Option<ExplanationStatus>,
    },
}

/// The review's live updates, as server-sent events, for as long as the page stays open. The work they report
/// (the analysis, the explanations) runs in the queue worker, another process, so the stream looks at the review
/// every second and sends what changed.
pub async fn index(review: Review) -> laravel::Result<EventStream> {
    let review_id = review.id;
    let mut seen = State::of(review_id).await?;

    let stream = EventStream::channel(async move |sender| {
        loop {
            task::sleep(1.second()).await;

            let now = State::of(review_id).await?;

            for event in seen.changes_to(&now) {
                sender.send(Json(event)).await?;
            }

            seen = now;
        }
    });

    // The page keeps listening while it is open, so the stream has no natural end to announce...
    Ok(stream.without_end_event())
}

/// The statuses the pages show, read in two small queries: the rounds of the review and the explanations of their
/// steps, without the diffs.
#[derive(Default, PartialEq)]
struct State {
    rounds: HashMap<u64, RoundStatus>,
    explanations: HashMap<u64, Option<ExplanationStatus>>,
}

impl State {
    async fn of(review_id: u64) -> laravel::Result<Self> {
        let rounds: HashMap<u64, RoundStatus> = db::table("review_rounds")
            .select(["id", "status"])
            .filter(col("review_id").eq(review_id))
            .get::<(u64, RoundStatus)>()
            .await?
            .into_iter()
            .collect();
        let ids: Vec<u64> = rounds.keys().copied().collect();

        let explanations = db::table("steps")
            .select(["id", "explanation_status"])
            .filter(col("round_id").is_in(&ids))
            .get::<(u64, Option<ExplanationStatus>)>()
            .await?
            .into_iter()
            .collect();

        Ok(Self { rounds, explanations })
    }

    fn changes_to(&self, now: &Self) -> Vec<ReviewEvent> {
        let rounds = now
            .rounds
            .iter()
            .filter(|(id, status)| self.rounds.get(id) != Some(status))
            .map(|(&round_id, &status)| ReviewEvent::Round { round_id, status });

        let explanations = now
            .explanations
            .iter()
            .filter(|(id, status)| self.explanations.get(id).is_some_and(|seen| seen != *status))
            .map(|(&step_id, &status)| ReviewEvent::Explanation { step_id, status });

        rounds.chain(explanations).collect()
    }
}
