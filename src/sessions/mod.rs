//! The agent's session behind a reviewed change: which one most likely made it, and what the person asked for in it.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use laravel::db::{self, col};
use laravel::task;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::agents::{Agent, ClaudeCode, Session, Turn};
use crate::git::{self, Change};
use crate::models::{Intent, Repository, Request, RunPurpose};

/// How every task of the panel opens its first prompt, which tells the panel's own sessions from the person's: the ones
/// `agent_runs` records are skipped without being read, but its rows go away with a review or with the database.
pub const HELPING: &str = "Você está ajudando uma pessoa a revisar uma mudança de código feita por um agente de IA.";
pub const TALKING: &str =
    "Você está conversando com uma pessoa que revisa uma mudança de código feita por um agente de IA.";

/// A session the reviewer may link to a review, and why it could be the one that made the change.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Candidate {
    pub id: String,
    pub title: String,
    pub started_at: Timestamp,
    pub ended_at: Timestamp,
    pub reason: String,
}

/// The repository's sessions, the likeliest first, and the one to suggest, when one is likely enough.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Candidates {
    pub sessions: Vec<Candidate>,
    pub suggested: Option<String>,
}

/// The session picked for a review, ready to be recorded in it.
#[derive(Debug, PartialEq)]
pub struct Import {
    pub session_id: String,
    pub reason: String,
    pub intent: Intent,
}

/// The sessions that ran in the repository, or in a worktree of it, ranked by how well they match `change`, made on
/// `head`, when it is known.
pub async fn candidates(repository: &Repository, head: Option<&str>, change: Change) -> laravel::Result<Candidates> {
    let root = PathBuf::from(&repository.path);
    let head = head.map(str::to_owned);
    let ignored = panel_sessions().await?;

    task::spawn_blocking(move || {
        let folders = git::checkouts(&root);
        let branch = head.map(|head| git::checkout_name(&root, &head));

        let mut matches: Vec<(Match, Session)> = ClaudeCode::configured()
            .sessions(&folders, &ignored)
            .into_iter()
            .filter(|session| !is_from_panel(session))
            .map(|session| (Match::of(&session, branch.as_deref(), &change, &folders), session))
            .collect();

        matches.sort_by(|(a, first), (b, second)| {
            b.score()
                .total_cmp(&a.score())
                .then_with(|| second.ended_at.cmp(&first.ended_at))
        });

        Candidates {
            suggested: matches
                .iter()
                .find(|(found, _)| found.is_likely())
                .map(|(_, session)| session.id.clone()),
            sessions: matches
                .into_iter()
                .map(|(found, session)| Candidate {
                    reason: found.reason(),
                    id: session.id,
                    title: session.title,
                    started_at: session.started_at,
                    ended_at: session.ended_at,
                })
                .collect(),
        }
    })
    .await
    .map_err(Into::into)
}

/// Reads what was asked in the session for `change`, or none when the session isn't one of the repository's. `branches`
/// are the base and the one the change was made on, when they are known.
pub async fn import(
    repository: &Repository,
    session_id: &str,
    branches: Option<(&str, &str)>,
    change: Change,
) -> laravel::Result<Option<Import>> {
    if panel_sessions().await?.contains(session_id) {
        return Ok(None);
    }

    let root = PathBuf::from(&repository.path);
    let session_id = session_id.to_owned();
    let branches = branches.map(|(base, head)| (base.to_owned(), head.to_owned()));

    task::spawn_blocking(move || {
        let folders = git::checkouts(&root);
        let session = ClaudeCode::configured()
            .session(&folders, &session_id)
            .filter(|session| !is_from_panel(session))?;
        let branches =
            branches.map(|(base, head)| (git::checkout_name(&root, &base), git::checkout_name(&root, &head)));
        let branches = branches.as_ref().map(|(base, branch)| (base.as_str(), branch.as_str()));
        let reason = Match::of(&session, branches.map(|(_, branch)| branch), &change, &folders).reason();

        Some(Import {
            session_id,
            reason,
            intent: intent(session, branches),
        })
    })
    .await
    .map_err(Into::into)
}

/// The sessions the panel started itself, for explanations and chats, which run in the repository too. The batch is the
/// exception: it goes on with the session that wrote the code.
async fn panel_sessions() -> laravel::Result<HashSet<String>> {
    // Without the model, whose log of each run can be large...
    let sessions = db::table("agent_runs")
        .select(["session_id"])
        .filter(col("purpose").ne(RunPurpose::ApplyBatch))
        .filter(col("session_id").is_not_null())
        .get::<(String,)>()
        .await?;

    Ok(sessions.into_iter().map(|(id,)| id).collect())
}

fn is_from_panel(session: &Session) -> bool {
    session
        .turns
        .first()
        .is_some_and(|turn| turn.prompt.starts_with(HELPING) || turn.prompt.starts_with(TALKING))
}

/// What was asked for the change on `branch`. A session may go through several branches, so only the requests answered
/// on this one count, and those on the base right before them, where the work was asked for or planned. When no request
/// was answered on the branch, the reviewer picked the session knowing better, and all of them count, as they do when the
/// branch isn't known.
fn intent(session: Session, branches: Option<(&str, &str)>) -> Intent {
    let mut kept: Vec<Turn> = Vec::new();
    let total = session.turns.len();

    if let Some((base, branch)) = branches.filter(|(_, branch)| session.worked_on(branch)) {
        let mut leads_to_branch = false;

        for turn in session.turns.into_iter().rev() {
            let is_only_on_base = turn.branches.iter().all(|name| name == base);

            leads_to_branch = turn.branches.contains(branch) || (leads_to_branch && is_only_on_base);

            if leads_to_branch {
                kept.push(turn);
            }
        }

        kept.reverse();
    } else {
        kept = session.turns;
    }

    Intent {
        left_out: (total - kept.len()) as u32,
        plan: kept.iter().rev().find_map(|turn| turn.plan.clone()),
        requests: kept
            .into_iter()
            .map(|turn| Request {
                text: turn.prompt,
                sent_at: turn.sent_at,
            })
            .collect(),
        skills: session.skills,
    }
}

/// How a session compares to a change, in the criteria that say who made it.
struct Match {
    same_branch: bool,
    edited: usize,
    files: usize,
    /// How long the last commit was made after the session ended, or before it started; zero during it. None when
    /// nobody knows when it was.
    distance: Option<Distance>,
}

#[derive(Clone, Copy)]
enum Distance {
    During,
    EndedBefore(i64),
    StartedAfter(i64),
}

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

impl Match {
    fn of(session: &Session, branch: Option<&str>, change: &Change, folders: &[PathBuf]) -> Self {
        let was_edited = |file: &String| {
            folders
                .iter()
                .any(|folder| session.edited.contains(&Path::new(folder).join(file)))
        };
        let (started, ended) = (session.started_at.as_second(), session.ended_at.as_second());

        Self {
            same_branch: branch.is_some_and(|branch| session.worked_on(branch)),
            edited: change.files.iter().filter(|file| was_edited(file)).count(),
            files: change.files.len(),
            distance: change.committed_at.map(|committed| match committed.as_second() {
                committed if committed < started => Distance::StartedAfter(started - committed),
                committed if committed > ended => Distance::EndedBefore(committed - ended),
                _ => Distance::During,
            }),
        }
    }

    /// The branch weighs more than the files and the time together, and the files more than the time.
    fn score(&self) -> f64 {
        let branch = if self.same_branch { 4.0 } else { 0.0 };
        let closeness = match self.distance {
            Some(Distance::During) => 1.0,
            Some(Distance::EndedBefore(seconds) | Distance::StartedAfter(seconds)) => {
                1.0 / (1.0 + seconds as f64 / HOUR as f64)
            }
            None => 0.0,
        };

        branch + 2.0 * self.coverage() + closeness
    }

    fn coverage(&self) -> f64 {
        self.edited as f64 / self.files.max(1) as f64
    }

    /// A branch in common alone is not enough: a session may only have started on the branch before moving on.
    fn is_likely(&self) -> bool {
        let made_the_commit = matches!(self.distance, Some(Distance::During));

        (self.same_branch && (self.edited > 0 || made_the_commit)) || self.coverage() >= 0.5
    }

    fn reason(&self) -> String {
        let mut reasons = Vec::new();

        if self.same_branch {
            reasons.push("mesma branch".to_owned());
        }

        if self.edited > 0 {
            let files = if self.files == 1 { "arquivo" } else { "arquivos" };
            reasons.push(format!("editou {} de {} {files} do diff", self.edited, self.files));
        }

        match self.distance {
            Some(Distance::During) => reasons.push("último commit feito durante a sessão".to_owned()),
            Some(Distance::EndedBefore(seconds)) if seconds < DAY => {
                reasons.push(format!("terminou {} antes do último commit", duration(seconds)));
            }
            Some(Distance::StartedAfter(seconds)) if seconds < DAY => {
                reasons.push(format!("começou {} depois do último commit", duration(seconds)));
            }
            _ => {}
        }

        if reasons.is_empty() {
            reasons.push("mesmo repositório".to_owned());
        }

        reasons.join(", ")
    }
}

fn duration(seconds: i64) -> String {
    match seconds {
        ..MINUTE => "menos de 1 min".to_owned(),
        MINUTE..HOUR => format!("{} min", seconds / MINUTE),
        _ => format!("{} h", seconds / HOUR),
    }
}
