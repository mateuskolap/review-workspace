export interface Repository {
    id: number;
    name: string;
    path: string;
    default_branch: string;
    settings: RepositorySettings;
    created_at: string;
    updated_at: string;
}

/** A repository on the home page, with what its reviews add up to, counting only the latest round of each. */
export interface RepositoryOverview extends Repository {
    /** The branch checked out in its folder; null when there is none. */
    current_branch: string | null;
    /** False when its folder can't be read, such as one that moved. */
    readable: boolean;
    open: number;
    completed: number;
    /** The steps with any decision, in the rounds in review. */
    decided: number;
    steps: number;
    /** How long the steps left to decide should take. */
    seconds_left: number;
    analyzing: number;
    /** In review, with every step decided. */
    to_close: number;
    batch_sent: number;
    failed: number;
    /** When something last happened in a review; null without reviews. */
    last_activity_at: string | null;
}

/** How large a round may be before the panel offers to divide it. */
export interface RepositorySettings {
    /** Counting only the steps with something to review. */
    max_steps: number;
    max_minutes: number;
}

export type ReviewStatus = 'open' | 'completed';

export type SourceType = 'branches' | 'patch' | 'github_pr';

export interface BranchesSource {
    base: string;
    head: string;
}

/** A change that came as a `.patch`, by the name the reviewer gave it. */
export interface PatchSource {
    name: string;
}

export interface Review {
    id: number;
    repository_id: number;
    source_type: SourceType;
    source: BranchesSource | PatchSource;
    /** The agent that made the change and its session, when the reviewer linked one. */
    agent: 'claude_code' | null;
    agent_session_id: string | null;
    /** Why the session was taken for the one that made the change. */
    session_match_reason: string | null;
    status: ReviewStatus;
    created_at: string;
    updated_at: string;
    repository?: Repository;
}

/** What the person asked the agent for, imported from its session. */
export interface Intent {
    requests: { text: string; sent_at: string }[];
    /** The last plan the agent presented, in Markdown. */
    plan: string | null;
    skills: string[];
    /** How many requests of the session were about other branches. */
    left_out: number;
}

/** A session of the agent that may have made the change under review. */
export interface AgentSession {
    id: string;
    title: string;
    started_at: string;
    ended_at: string;
    /** What it has in common with the change. */
    reason: string;
}

export type RoundStatus = 'analyzing' | 'in_review' | 'batch_sent' | 'closed' | 'failed';

export interface ReviewRound {
    id: number;
    review_id: number;
    number: number;
    /** The commits the round goes from and to; null when the change is a patch. */
    base_ref: string | null;
    head_ref: string | null;
    uncommitted_files: string[];
    status: RoundStatus;
    /** Null until the reviewer asks to compare the change with what was asked for. */
    adherence_status: AdherenceStatus | null;
    /** Why the last comparison failed. */
    adherence_error: string | null;
    /** Null in a round with no earlier requests to check. */
    evaluation_status: EvaluationStatus | null;
    /** Why the last check failed. */
    evaluation_error: string | null;
    /** Null in the rounds made before there were estimates. */
    estimated_minutes: number | null;
    /** Null until the reviewer accepts or declines dividing the round into parts. */
    split: 'accepted' | 'declined' | null;
    /** Null while the round is a single script. */
    titles_status: 'generating' | 'ready' | 'failed' | null;
    /** Why the parts have no titles. */
    titles_error: string | null;
    /** The step the reviewer last opened while the round was in review; null until they open one. */
    last_step_id: number | null;
    created_at: string;
    updated_at: string;
}

/** A stretch of a large round's script, which depends on nothing but itself and the parts before it. */
export interface RoundPart {
    id: number;
    round_id: number;
    position: number;
    /** Null until the AI names it. */
    title: string | null;
}

/** A round without its diff, for moving between the rounds of a review. */
export interface RoundSummary {
    id: number;
    number: number;
    status: RoundStatus;
    base_ref: string | null;
    head_ref: string | null;
}

export type EvaluationStatus = 'generating' | 'ready' | 'failed';

export type AdherenceStatus = 'generating' | 'ready' | 'failed';

/** The AI's comparison between what was asked and what was done. */
export interface Adherence {
    model: string;
    summary: string;
    not_done: AdherenceNote[];
    not_asked: AdherenceNote[];
    /** How many steps were too large for the AI to be shown their code. */
    unseen_steps: number;
}

export interface AdherenceNote {
    text: string;
    /** The ids of the steps it is about. */
    steps: number[];
}

export interface FileChange {
    path: string;
    old_path: string | null;
    status: 'added' | 'modified' | 'deleted' | 'renamed';
    additions: number;
    deletions: number;
    binary: boolean;
}

export type StepKind = 'symbol' | 'hunk' | 'cycle_group' | 'generated' | 'moved';

export type SymbolKind =
    | 'function'
    | 'method'
    | 'struct'
    | 'enum'
    | 'trait'
    | 'impl'
    | 'module'
    | 'class'
    | 'interface'
    | 'type_alias'
    | 'test'
    | 'test_group'
    | 'computed'
    | 'watcher'
    | 'props'
    | 'emits'
    | 'composable'
    | 'vue_template';

export type ChangeType = 'added' | 'modified' | 'deleted' | 'renamed' | 'moved';

export type Decision = 'pending' | 'approved' | 'change_requested' | 'doubt' | 'revert_requested';

export interface ChangeRequest {
    id: number;
    step_id: number;
    kind: 'change' | 'revert';
    body: string | null;
    status: 'pending' | 'sent' | 'addressed' | 'not_addressed' | 'dismissed';
    /** The last round that looked at whether it was met. */
    evaluated_in_round_id: number | null;
    evaluation: Evaluation | null;
}

/** The AI's opinion on whether a request was met; the request's status has the reviewer's last word. */
export interface Evaluation {
    model: string;
    addressed: boolean;
    note: string;
    /** The ids of the steps that answer the request. */
    steps: number[];
}

/** A request with the step it was made on and that step's round. */
export interface AskedRequest extends ChangeRequest {
    step: Step;
    round: RoundSummary;
}

export interface Step {
    id: number;
    round_id: number;
    position: number;
    /** The part of the round it is in; null when the round is a single script. */
    part_id: number | null;
    kind: StepKind;
    language: string | null;
    file_path: string;
    symbol_name: string | null;
    symbol_kind: SymbolKind | null;
    change_type: ChangeType;
    lines_changed: number;
    /** Null in the steps made before there were estimates. */
    estimated_seconds: number | null;
    /** For a test, the step of the symbol it tests. */
    tests_step_id: number | null;
    /** For a symbol that moved, the file it was in, when it was another one. */
    previous_file_path: string | null;
    /** For a symbol that moved, the name it had, when it was another one. */
    previous_symbol_name: string | null;
    decision: Decision;
    time_spent_seconds: number;
    /** Null when nothing is explaining the step, and always for the steps the AI never explains. */
    explanation_status: ExplanationStatus | null;
    /** Why the last attempt to explain the step failed. */
    explanation_error: string | null;
}

export type ExplanationStatus = 'generating' | 'ready' | 'failed';

/** What a run of added or removed lines does, and why. */
export interface ChangeNote {
    kind: 'insertion' | 'deletion';
    file_path: string;
    /** The run's lines: in the new file for an insertion, in the old one for a deletion. */
    start: number;
    end: number;
    explanation: string;
}

/** The AI's explanation of a step. */
export interface Explanation {
    /** The model that wrote it. */
    model: string | null;
    summary: string;
    /** One note per insertion and per deletion, in the order of the diff. */
    changes: ChangeNote[];
    impacts: string[];
    /** The paths of the conventions that apply to the step; null when it was not checked against them. */
    conventions: string[] | null;
}

/** A rule of the reviewed repository that a step breaks. */
export interface ConventionFinding {
    id: number;
    step_id: number;
    /** The document the rule is written in. */
    skill_path: string;
    rule: string;
    message: string;
    /** Null when the session doesn't tell, or the rule isn't from a skill. */
    skill_loaded_by_agent: boolean | null;
}

/** A document of conventions of the reviewed repository. */
export interface Convention {
    path: string;
    kind: 'instructions' | 'skill' | 'command';
    name: string;
    description: string | null;
    /** In Markdown. */
    content: string;
    loaded_by_agent: boolean | null;
}

export type MessageStatus = 'generating' | 'ready' | 'failed';

/** Something the AI did while it answered. */
export interface ToolUse {
    id: string;
    kind: 'command' | 'read' | 'search' | 'edit' | 'other';
    /** The command it ran, the file it read or edited, or what it searched for. */
    detail: string;
    /** The end of what a command printed. */
    output: string | null;
    status: 'running' | 'done' | 'failed';
    /** Where in the message's text it happened. */
    position: number;
}

/** One question of the reviewer, or one answer of the AI, which grows while the AI writes it. */
export interface Message {
    id: number;
    conversation_id: number;
    role: 'user' | 'assistant';
    /** The AI answers in Markdown. */
    content: string;
    events: ToolUse[];
    status: MessageStatus;
    /** Why the answer failed. */
    error: string | null;
    model: string | null;
}

/** Something handed to the agent's own session at the end of a round, with what the agent did about it. */
export interface Delivery {
    id: number;
    round_id: number;
    /** The round's requests, or a request to commit what was left uncommitted. */
    kind: 'batch' | 'commit';
    body: string;
    /** Null when the choice was left to the agent. */
    model: string | null;
    /** `by_hand` when the reviewer took it to the agent themselves. */
    status: 'sending' | 'done' | 'failed' | 'by_hand';
    /** In Markdown. */
    content: string;
    events: ToolUse[];
    /** Why the agent did not finish. */
    error: string | null;
    /** The files with uncommitted changes before the round's first delivery. */
    uncommitted_before: string[];
    created_at: string;
}

/** Where the agent works on a batch: the folder with the reviewed branch checked out. */
export interface Destination {
    branch: string;
    /** Null when the branch isn't checked out anywhere. */
    folder: string | null;
    /** What the repository's own folder has checked out. */
    current_branch: string | null;
    uncommitted_files: string[];
}

/** For each step, by id, the ids of the steps before it that it uses. Steps that use nothing are left out. */
export type Dependencies = Record<number, number[]>;

/** A symbol on the other end of a use of a step's symbol, changed or not: someone who calls it, or someone it calls. */
export interface StepLink {
    id: number;
    step_id: number;
    direction: 'caller' | 'callee';
    file_path: string;
    symbol_name: string;
    symbol_kind: SymbolKind;
    line: number;
    /** The step of the linked symbol, when it changed in the same round. */
    linked_step_id: number | null;
}

export type RunStatus = 'queued' | 'running' | 'succeeded' | 'failed';

export type RunPurpose =
    | 'explain'
    | 'conventions'
    | 'intent'
    | 'chat'
    | 'evaluate_requests'
    | 'apply_batch'
    | 'title_parts'
    | 'diagnostic';

export interface AgentRun {
    id: number;
    review_id: number | null;
    purpose: RunPurpose;
    status: RunStatus;
    command: string;
    session_id: string | null;
    error: string | null;
    started_at: string | null;
    finished_at: string | null;
    created_at: string;
    updated_at: string;
}

/** A model the reviewer can pick for the AI's tasks. */
export interface AgentModel {
    /** What the agent's command line takes, such as `sonnet`. */
    id: string;
    label: string;
}

/** A file a step changes, whole as it is after the change, with only the step's own lines added or removed. */
export interface FileView {
    path: string;
    lines: {
        kind: 'context' | 'added' | 'removed';
        old_number: number | null;
        new_number: number | null;
        text: string;
    }[];
}

/** A review of a repository, with what was done in it. */
export interface HistoryEntry {
    review: Review;
    /** The first one first. */
    rounds: HistoryRound[];
    /** The chat about the whole review. */
    chat: HistoryChat | null;
    /** A step to open the chat about the whole review on; null while there is no script. */
    chat_step_id: number | null;
    /** Where the text searched for shows up; empty when only the review's name has it, or without a search. */
    matches: HistoryMatch[];
}

export interface HistoryRound {
    id: number;
    number: number;
    status: RoundStatus;
    created_at: string;
    /** How many steps have each decision; the ones no step has are left out. */
    decisions: Partial<Record<Decision, number>>;
    requests: (ChangeRequest & { step: StepPlace })[];
    chats: HistoryChat[];
}

/** A conversation, by what it started with. */
export interface HistoryChat {
    id: number;
    /** Null in the chat about the whole review. */
    step: StepPlace | null;
    first_question: string;
    questions: number;
    last_asked_at: string;
}

/** What tells a step from the others. */
export interface StepPlace {
    id: number;
    round_id: number;
    position: number;
    file_path: string;
    symbol_name: string | null;
}

export interface HistoryMatch {
    kind: 'request' | 'question' | 'answer';
    /** Null in the chat about the whole review. */
    step: StepPlace | null;
    /** Null when what matches is the name of the step. */
    excerpt: { before: string; found: string; after: string } | null;
}
