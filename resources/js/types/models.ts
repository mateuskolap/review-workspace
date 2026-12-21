export interface Repository {
    id: number;
    name: string;
    path: string;
    default_branch: string;
    settings: Record<string, unknown>;
    created_at: string;
    updated_at: string;
    reviews_count?: number;
}

export type ReviewStatus = 'open' | 'completed';

export type SourceType = 'branches' | 'patch' | 'github_pr';

export interface BranchesSource {
    base: string;
    head: string;
}

export interface Review {
    id: number;
    repository_id: number;
    source_type: SourceType;
    source: BranchesSource;
    status: ReviewStatus;
    created_at: string;
    updated_at: string;
    repository?: Repository;
    rounds_count?: number;
}

export type RoundStatus = 'analyzing' | 'in_review' | 'batch_sent' | 'closed' | 'failed';

export interface ReviewRound {
    id: number;
    review_id: number;
    number: number;
    base_ref: string | null;
    head_ref: string | null;
    uncommitted_files: string[];
    status: RoundStatus;
    created_at: string;
    updated_at: string;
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
    status: 'pending';
}

export interface Step {
    id: number;
    round_id: number;
    position: number;
    kind: StepKind;
    language: string | null;
    file_path: string;
    symbol_name: string | null;
    symbol_kind: SymbolKind | null;
    change_type: ChangeType;
    lines_changed: number;
    /** For a test, the step of the symbol it tests. */
    tests_step_id: number | null;
    /** For a symbol that moved, the file it was in, when it was another one. */
    previous_file_path: string | null;
    /** For a symbol that moved, the name it had, when it was another one. */
    previous_symbol_name: string | null;
    decision: Decision;
    time_spent_seconds: number;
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
