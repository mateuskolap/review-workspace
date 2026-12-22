use laravel::config::Section;
use laravel::time::ExactDuration;

/// How the panel runs the reviewer's local agent.
#[derive(Debug, Clone, Section)]
pub struct Agents {
    /// The most agent processes running at once, across the server and the queue worker.
    #[env("AGENT_MAX_CONCURRENT_RUNS", default = 2)]
    pub max_concurrent_runs: usize,

    /// The Claude Code program: a name looked up in `PATH`, or a full path.
    #[env("CLAUDE_BINARY", default = "claude")]
    pub claude_binary: String,

    /// Where Claude Code keeps its settings and sessions, when it isn't `~/.claude`. The variable is Claude Code's own.
    #[env("CLAUDE_CONFIG_DIR")]
    pub claude_config_dir: Option<String>,

    /// How long one run may take before it is stopped.
    #[env("AGENT_RUN_TIMEOUT", minutes, default = 15)]
    pub timeout: ExactDuration,

    /// How long the agent may work on a batch of requests, which takes longer than reading code.
    #[env("AGENT_BATCH_TIMEOUT", minutes, default = 60)]
    pub batch_timeout: ExactDuration,
}
