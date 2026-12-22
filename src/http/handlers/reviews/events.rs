use std::collections::HashMap;
use std::time::Duration;

use laravel::db::{self, col};
use laravel::http::sse::EventStream;
use laravel::prelude::*;
use laravel::task;
use serde::Serialize;

use crate::models::{
    AdherenceStatus, Conversation, Delivery, EvaluationStatus, ExplanationStatus, Message, MessageStatus, Review,
    ReviewRound, RoundStatus, TitlesStatus,
};

/// Something that changed in a review, for the pages showing it.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ReviewEvent {
    /// A round's status changed, such as when its analysis ended.
    Round { round_id: u64, status: RoundStatus },
    /// The analysis of a round's adherence to what was asked started, ended, or failed.
    Adherence {
        round_id: u64,
        status: Option<AdherenceStatus>,
    },
    /// The check of the earlier requests in a round started, ended, or failed.
    Evaluation {
        round_id: u64,
        status: Option<EvaluationStatus>,
    },
    /// The AI started naming the parts of a round, ended, or failed.
    Titles {
        round_id: u64,
        status: Option<TitlesStatus>,
    },
    /// A step's explanation started, ended, or failed.
    Explanation {
        step_id: u64,
        status: Option<ExplanationStatus>,
    },
    /// A message arrived in one of the review's chats, or an answer grew or ended. It carries the whole message, so
    /// a page that missed one catches up with the next.
    Message {
        /// The step the chat is about; none in the chat about the whole review.
        step_id: Option<u64>,
        message: Box<Message>,
    },
    /// Something went to the agent's session, or its work on it moved on or ended. It carries the whole delivery.
    Delivery { delivery: Box<Delivery> },
}

/// How often the stream looks at the review, and how often while the AI is answering in one of its chats.
const LOOK_EVERY: Duration = Duration::from_secs(1);
const FOLLOW_EVERY: Duration = Duration::from_millis(250);

/// The review's live updates, as server-sent events, for as long as the page stays open. The work they report
/// (the analysis, the explanations, the chats) runs in the queue worker, another process, so the stream looks at the
/// review every second, or more often while the AI answers in a chat, and sends what changed.
pub async fn index(review: Review) -> laravel::Result<EventStream> {
    let review_id = review.id;
    let mut seen = State::of(review_id).await?;
    let mut chats = Chats::of(review_id).await?;
    let mut delivered = last_delivery(review_id).await?;

    let stream = EventStream::channel(async move |sender| {
        loop {
            task::sleep(if chats.is_answering() { FOLLOW_EVERY } else { LOOK_EVERY }).await;

            let now = State::of(review_id).await?;

            for event in seen.changes_to(&now) {
                sender.send(Json(event)).await?;
            }

            seen = now;

            for event in chats.news().await? {
                sender.send(Json(event)).await?;
            }

            let delivery = last_delivery(review_id).await?;

            if let Some(delivery) = &delivery
                && !delivered.is_some_and(|seen| is_same_delivery(&seen, delivery))
            {
                let delivery = Box::new(delivery.clone());
                sender.send(Json(ReviewEvent::Delivery { delivery })).await?;
            }

            delivered = delivery;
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
    adherences: HashMap<u64, Option<AdherenceStatus>>,
    evaluations: HashMap<u64, Option<EvaluationStatus>>,
    titles: HashMap<u64, Option<TitlesStatus>>,
    explanations: HashMap<u64, Option<ExplanationStatus>>,
}

#[derive(db::FromRow)]
struct RoundStatuses {
    id: u64,
    status: RoundStatus,
    adherence_status: Option<AdherenceStatus>,
    evaluation_status: Option<EvaluationStatus>,
    titles_status: Option<TitlesStatus>,
}

impl State {
    async fn of(review_id: u64) -> laravel::Result<Self> {
        let statuses: Vec<RoundStatuses> = db::table("review_rounds")
            .select(["id", "status", "adherence_status", "evaluation_status", "titles_status"])
            .filter(col("review_id").eq(review_id))
            .get()
            .await?;
        let rounds: HashMap<u64, RoundStatus> = statuses.iter().map(|round| (round.id, round.status)).collect();
        let adherences = statuses
            .iter()
            .map(|round| (round.id, round.adherence_status))
            .collect();
        let evaluations = statuses
            .iter()
            .map(|round| (round.id, round.evaluation_status))
            .collect();
        let titles = statuses.iter().map(|round| (round.id, round.titles_status)).collect();
        let ids: Vec<u64> = rounds.keys().copied().collect();

        let explanations = db::table("steps")
            .select(["id", "explanation_status"])
            .filter(col("round_id").is_in(&ids))
            .get::<(u64, Option<ExplanationStatus>)>()
            .await?
            .into_iter()
            .collect();

        Ok(Self {
            rounds,
            adherences,
            evaluations,
            titles,
            explanations,
        })
    }

    fn changes_to(&self, now: &Self) -> Vec<ReviewEvent> {
        let rounds = now
            .rounds
            .iter()
            .filter(|(id, status)| self.rounds.get(id) != Some(status))
            .map(|(&round_id, &status)| ReviewEvent::Round { round_id, status });

        let adherences = now
            .adherences
            .iter()
            .filter(|(id, status)| self.adherences.get(id).is_some_and(|seen| seen != *status))
            .map(|(&round_id, &status)| ReviewEvent::Adherence { round_id, status });

        let evaluations = now
            .evaluations
            .iter()
            .filter(|(id, status)| self.evaluations.get(id).is_some_and(|seen| seen != *status))
            .map(|(&round_id, &status)| ReviewEvent::Evaluation { round_id, status });

        let titles = now
            .titles
            .iter()
            .filter(|(id, status)| self.titles.get(id).is_some_and(|seen| seen != *status))
            .map(|(&round_id, &status)| ReviewEvent::Titles { round_id, status });

        let explanations = now
            .explanations
            .iter()
            .filter(|(id, status)| self.explanations.get(id).is_some_and(|seen| seen != *status))
            .map(|(&step_id, &status)| ReviewEvent::Explanation { step_id, status });

        rounds
            .chain(adherences)
            .chain(evaluations)
            .chain(titles)
            .chain(explanations)
            .collect()
    }
}

/// The review's chats as the page last saw them. Only the answers being written change, so only those and the messages
/// that came after are read again.
struct Chats {
    review_id: u64,
    last_id: u64,
    /// The answers still being written, as last sent; none until they are.
    answering: HashMap<u64, Option<Message>>,
}

impl Chats {
    async fn of(review_id: u64) -> laravel::Result<Self> {
        let conversations = conversations(review_id).await?;
        let ids: Vec<u64> = conversations.keys().copied().collect();

        let last = Message::query()
            .filter(Message::conversation_id.is_in(&ids))
            .order_by(Message::id.desc())
            .first()
            .await?;
        let answering = Message::query()
            .filter(Message::conversation_id.is_in(&ids))
            .filter(Message::status.eq(MessageStatus::Generating))
            .get()
            .await?;

        Ok(Self {
            review_id,
            last_id: last.map_or(0, |message| message.id),
            answering: answering.into_iter().map(|message| (message.id, None)).collect(),
        })
    }

    fn is_answering(&self) -> bool {
        !self.answering.is_empty()
    }

    async fn news(&mut self) -> laravel::Result<Vec<ReviewEvent>> {
        let conversations = conversations(self.review_id).await?;
        let ids: Vec<u64> = conversations.keys().copied().collect();
        let answering: Vec<u64> = self.answering.keys().copied().collect();

        let messages = Message::query()
            .filter(Message::conversation_id.is_in(&ids))
            .filter(Message::id.gt(self.last_id) | Message::id.is_in(&answering))
            .order_by(Message::id)
            .get()
            .await?;
        let mut events = Vec::new();

        for message in messages {
            self.last_id = self.last_id.max(message.id);

            let sent = self.answering.remove(&message.id).flatten();

            if message.status == MessageStatus::Generating {
                self.answering.insert(message.id, Some(message.clone()));
            }

            if !sent.is_some_and(|sent| is_same(&sent, &message)) {
                events.push(ReviewEvent::Message {
                    step_id: conversations.get(&message.conversation_id).copied().flatten(),
                    message: Box::new(message),
                });
            }
        }

        Ok(events)
    }
}

fn is_same(sent: &Message, message: &Message) -> bool {
    sent.status == message.status && sent.content == message.content && *sent.events == *message.events
}

/// The step each of the review's chats is about, by the chat's id.
async fn conversations(review_id: u64) -> laravel::Result<HashMap<u64, Option<u64>>> {
    let conversations = Conversation::query()
        .filter(Conversation::review_id.eq(review_id))
        .get()
        .await?;

    Ok(conversations
        .into_iter()
        .map(|conversation| (conversation.id, conversation.step_id))
        .collect())
}

/// The last thing the review handed to the agent, the only one it can still be working on.
async fn last_delivery(review_id: u64) -> laravel::Result<Option<Delivery>> {
    Delivery::query()
        .has_where(Delivery::round, ReviewRound::review_id.eq(review_id))
        .order_by(Delivery::id.desc())
        .first()
        .await
}

fn is_same_delivery(sent: &Delivery, delivery: &Delivery) -> bool {
    sent.id == delivery.id
        && sent.status == delivery.status
        && sent.content == delivery.content
        && *sent.events == *delivery.events
}
