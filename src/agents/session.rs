use std::collections::BTreeSet;
use std::path::PathBuf;

use laravel::time::Timestamp;

/// A conversation someone had with the agent, read from the files the agent keeps, in terms every agent shares.
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub id: String,
    /// The name the agent or the person gave it, or its first prompt.
    pub title: String,
    pub started_at: Timestamp,
    pub ended_at: Timestamp,
    /// Each request of the person, with what the agent did until the next one.
    pub turns: Vec<Turn>,
    /// Every file the agent seems to have written to, by absolute path. It may name files it only read, or paths that
    /// don't exist: a shell command doesn't say what it writes.
    pub edited: BTreeSet<PathBuf>,
    /// The skills the agent loaded, in order.
    pub skills: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub prompt: String,
    pub sent_at: Timestamp,
    /// The git branches that were checked out during the turn.
    pub branches: BTreeSet<String>,
    /// The last plan the agent presented in the turn.
    pub plan: Option<String>,
}

impl Session {
    pub fn worked_on(&self, branch: &str) -> bool {
        self.turns.iter().any(|turn| turn.branches.contains(branch))
    }
}
