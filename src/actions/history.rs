use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{
    ChangeRequest, Conversation, Decision, MessageRole, Repository, Review, RoundStatus, Source, Step,
};

/// A review of the repository, with what was done in it.
#[derive(Debug, Serialize)]
pub struct Entry {
    pub review: Review,
    /// The first one first.
    pub rounds: Vec<RoundEntry>,
    /// The chat about the whole review.
    pub chat: Option<Chat>,
    /// A step to open the chat about the whole review on, as it lives beside the code; none while there is no script.
    pub chat_step_id: Option<u64>,
    /// Where the text searched for shows up in the review; empty when only its name has it, or without a search.
    pub matches: Vec<Match>,
}

#[derive(Debug, Serialize)]
pub struct RoundEntry {
    pub id: u64,
    pub number: u32,
    pub status: RoundStatus,
    pub created_at: Timestamp,
    /// How many steps have each decision.
    pub decisions: HashMap<Decision, u64>,
    /// In script order, as the chats.
    pub requests: Vec<Asked>,
    pub chats: Vec<Chat>,
}

#[derive(Debug, Serialize)]
pub struct Asked {
    #[serde(flatten)]
    pub request: ChangeRequest,
    pub step: StepPlace,
}

/// A conversation, by what it started with.
#[derive(Debug, Serialize)]
pub struct Chat {
    pub id: u64,
    /// None in the chat about the whole review.
    pub step: Option<StepPlace>,
    pub first_question: String,
    pub questions: usize,
    pub last_asked_at: Timestamp,
}

/// What tells a step from the others, without its diff, which can be large.
#[derive(Clone, Debug, db::FromRow, Serialize)]
pub struct StepPlace {
    pub id: u64,
    pub round_id: u64,
    pub position: u32,
    pub file_path: String,
    pub symbol_name: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Match {
    pub kind: MatchKind,
    /// The step it is about; none in the chat about the whole review.
    pub step: Option<StepPlace>,
    /// None when what matches is the name of the step.
    pub excerpt: Option<Excerpt>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchKind {
    Request,
    Question,
    Answer,
}

/// The text searched for, as it was written, with some of what is around it.
#[derive(Debug, PartialEq, Serialize)]
pub struct Excerpt {
    pub before: String,
    pub found: String,
    pub after: String,
}

#[derive(db::FromRow)]
struct RoundRow {
    id: u64,
    review_id: u64,
    number: u32,
    status: RoundStatus,
    last_step_id: Option<u64>,
    created_at: Timestamp,
}

#[derive(db::FromRow)]
struct MessageRow {
    conversation_id: u64,
    role: MessageRole,
    content: String,
    created_at: Timestamp,
}

/// The repository's reviews, the newest first. With `query`, only the ones that have it in their name, in a request, or
/// in a chat, whatever the case and the accents.
pub async fn of(repository: &Repository, query: Option<&str>) -> laravel::Result<Vec<Entry>> {
    let reviews = Review::query()
        .filter(Review::repository_id.eq(repository.id))
        .order_by(Review::created_at.desc())
        .order_by(Review::id.desc())
        .get()
        .await?;
    let review_ids: Vec<u64> = reviews.iter().map(|review| review.id).collect();

    let rounds: Vec<RoundRow> = db::table("review_rounds")
        .select(["id", "review_id", "number", "status", "last_step_id", "created_at"])
        .filter(col("review_id").is_in(&review_ids))
        .order_by("number")
        .get()
        .await?;
    let round_ids: Vec<u64> = rounds.iter().map(|round| round.id).collect();

    let mut decisions = decisions(&round_ids).await?;
    let first_steps: HashMap<u64, u64> = db::table("steps")
        .select(["round_id", "id"])
        .filter(col("round_id").is_in(&round_ids))
        .filter(col("position").eq(1))
        .get::<(u64, u64)>()
        .await?
        .into_iter()
        .collect();

    let requests = ChangeRequest::query()
        .has_where(ChangeRequest::step, Step::round_id.is_in(&round_ids))
        .get()
        .await?;
    let conversations = Conversation::query()
        .filter(Conversation::review_id.is_in(&review_ids))
        .get()
        .await?;
    let step_ids: Vec<u64> = requests
        .iter()
        .map(|request| request.step_id)
        .chain(conversations.iter().filter_map(|conversation| conversation.step_id))
        .collect();
    let steps = places(&step_ids).await?;
    let mut messages = messages(&conversations, query.is_some()).await?;

    let mut asked: HashMap<u64, Vec<Asked>> = HashMap::new();

    for request in requests {
        if let Some(step) = steps.get(&request.step_id).cloned() {
            asked.entry(step.round_id).or_default().push(Asked { request, step });
        }
    }

    // By review, each with the step it is about and what was said in it...
    let mut talks: HashMap<u64, Vec<Talk>> = HashMap::new();

    for conversation in conversations {
        talks.entry(conversation.review_id).or_default().push(Talk {
            id: conversation.id,
            step: conversation.step_id.and_then(|id| steps.get(&id).cloned()),
            messages: messages.remove(&conversation.id).unwrap_or_default(),
        });
    }

    let mut rows: HashMap<u64, Vec<RoundRow>> = HashMap::new();

    for round in rounds {
        rows.entry(round.review_id).or_default().push(round);
    }

    let entries = reviews.into_iter().filter_map(|review| {
        let rows = rows.remove(&review.id).unwrap_or_default();
        let mut talks = talks.remove(&review.id).unwrap_or_default();
        talks.sort_by_key(|talk| match &talk.step {
            Some(step) => (false, step.round_id, step.position),
            None => (true, 0, 0),
        });

        let chat_step_id = rows
            .iter()
            .rev()
            .find_map(|round| round.last_step_id.or_else(|| first_steps.get(&round.id).copied()));

        let rounds: Vec<RoundEntry> = rows
            .into_iter()
            .map(|round| {
                let mut requests = asked.remove(&round.id).unwrap_or_default();
                requests.sort_by_key(|asked| asked.step.position);

                RoundEntry {
                    id: round.id,
                    number: round.number,
                    status: round.status,
                    created_at: round.created_at,
                    decisions: decisions.remove(&round.id).unwrap_or_default(),
                    requests,
                    chats: talks
                        .iter()
                        .filter(|talk| talk.step.as_ref().is_some_and(|step| step.round_id == round.id))
                        .filter_map(Talk::chat)
                        .collect(),
                }
            })
            .collect();

        let matches = match query {
            Some(query) => {
                let matches = matches(query, &rounds, &talks);

                if matches.is_empty() && !is_named(&review, query) {
                    return None;
                }

                matches
            }
            None => Vec::new(),
        };

        Some(Entry {
            review,
            rounds,
            chat: talks.iter().find(|talk| talk.step.is_none()).and_then(Talk::chat),
            chat_step_id,
            matches,
        })
    });

    Ok(entries.collect())
}

async fn decisions(round_ids: &[u64]) -> laravel::Result<HashMap<u64, HashMap<Decision, u64>>> {
    let counts: Vec<(u64, Decision, u64)> = db::table("steps")
        .select((col("round_id"), col("decision"), col("id").count()))
        .filter(col("round_id").is_in(round_ids))
        .group_by(["round_id", "decision"])
        .get()
        .await?;
    let mut decisions: HashMap<u64, HashMap<Decision, u64>> = HashMap::new();

    for (round_id, decision, count) in counts {
        decisions.entry(round_id).or_default().insert(decision, count);
    }

    Ok(decisions)
}

async fn places(step_ids: &[u64]) -> laravel::Result<HashMap<u64, StepPlace>> {
    let steps: Vec<StepPlace> = db::table("steps")
        .select(["id", "round_id", "position", "file_path", "symbol_name"])
        .filter(col("id").is_in(step_ids))
        .get()
        .await?;

    Ok(steps.into_iter().map(|step| (step.id, step)).collect())
}

/// What was said in each conversation, oldest first. The answers, much longer than the questions, are read only to
/// search in them.
async fn messages(
    conversations: &[Conversation],
    with_answers: bool,
) -> laravel::Result<HashMap<u64, Vec<MessageRow>>> {
    let ids: Vec<u64> = conversations.iter().map(|conversation| conversation.id).collect();
    let mut query = db::table("messages")
        .select(["conversation_id", "role", "content", "created_at"])
        .filter(col("conversation_id").is_in(&ids))
        .order_by("id");

    if !with_answers {
        query = query.filter(col("role").eq(MessageRole::User));
    }

    let mut messages: HashMap<u64, Vec<MessageRow>> = HashMap::new();

    for message in query.get::<MessageRow>().await? {
        messages.entry(message.conversation_id).or_default().push(message);
    }

    Ok(messages)
}

struct Talk {
    id: u64,
    step: Option<StepPlace>,
    messages: Vec<MessageRow>,
}

impl Talk {
    fn chat(&self) -> Option<Chat> {
        let questions: Vec<&MessageRow> = self
            .messages
            .iter()
            .filter(|message| message.role == MessageRole::User)
            .collect();

        Some(Chat {
            id: self.id,
            step: self.step.clone(),
            first_question: questions.first()?.content.clone(),
            questions: questions.len(),
            last_asked_at: questions.last()?.created_at,
        })
    }
}

/// Whether the review's branches, or the name given to its patch, have the text.
fn is_named(review: &Review, query: &str) -> bool {
    match &review.source {
        Source::Branches { base, head } => [base, head].into_iter().any(|name| excerpt(name, query).is_some()),
        Source::Patch { name } => excerpt(name, query).is_some(),
    }
}

/// The requests with the text, then what was said with it in the chats.
fn matches(query: &str, rounds: &[RoundEntry], talks: &[Talk]) -> Vec<Match> {
    let requests = rounds.iter().flat_map(|round| &round.requests).filter_map(|asked| {
        let step = &asked.step;
        let excerpt = asked.request.body.as_deref().and_then(|body| excerpt(body, query));
        let is_step_named = || {
            [Some(&step.file_path), step.symbol_name.as_ref()]
                .into_iter()
                .flatten()
                .any(|name| self::excerpt(name, query).is_some())
        };

        (excerpt.is_some() || is_step_named()).then(|| Match {
            kind: MatchKind::Request,
            step: Some(step.clone()),
            excerpt,
        })
    });

    let messages = talks.iter().flat_map(|talk| {
        talk.messages.iter().filter_map(|message| {
            let (kind, excerpt) = match message.role {
                MessageRole::User => (MatchKind::Question, excerpt(&message.content, query)?),
                MessageRole::Assistant => (MatchKind::Answer, excerpt(&unmarked(&message.content), query)?),
            };

            Some(Match {
                kind,
                step: talk.step.clone(),
                excerpt: Some(excerpt),
            })
        })
    });

    requests.chain(messages).collect()
}

/// The answer without its marks of bold and code, which the reviewer never sees and which would split a phrase in two.
fn unmarked(markdown: &str) -> String {
    markdown.replace("**", "").replace('`', "")
}

/// How much of the text goes around what was found, in characters.
const BEFORE: usize = 60;
const AFTER: usize = 140;

/// Where the text has `query`, for the first time, whatever the case and the accents.
fn excerpt(text: &str, query: &str) -> Option<Excerpt> {
    let query: Vec<char> = query.chars().map(fold).collect();
    let folded: Vec<char> = text.chars().map(fold).collect();
    let start = folded.windows(query.len()).position(|window| window == query)?;
    let end = start + query.len();

    // Each character folds into one, so the places are the same in the text as it was written...
    let characters: Vec<char> = text.chars().collect();
    let from = start.saturating_sub(BEFORE);
    let to = (end + AFTER).min(characters.len());
    let before: String = characters[from..start].iter().collect();
    let after: String = characters[end..to].iter().collect();

    Some(Excerpt {
        before: if from > 0 { format!("…{before}") } else { before },
        found: characters[start..end].iter().collect(),
        after: if to < characters.len() {
            format!("{after}…")
        } else {
            after
        },
    })
}

/// The character without its case and accent, and any space as a plain one, so a line break in the text is no obstacle.
fn fold(character: char) -> char {
    match character.to_lowercase().next().unwrap_or(character) {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        space if space.is_whitespace() => ' ',
        other => other,
    }
}
