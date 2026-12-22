---
name: review-workspace-overview
description: Conceptual overview of review-workspace, the product built in this repository — a local web panel that turns a change made by an AI coding agent into a guided, dependency-ordered code review, with an explanation for every insertion and deletion, chat with the local AI, and corrections sent back to the same agent. Covers the problem, the review flow, the product principles, the domain vocabulary (review, round, part, step, decision, batch, agent session), and what is in v1 versus later. Use it whenever you need the product's purpose before planning, naming, or prioritizing anything; when creating a feature, page, model, or interface copy; when the user asks what the project is or mentions reviews, rounds, steps, the review script (roteiro), decisions, batches (lote), agent sessions, Claude Code, skills checks, or the spec. Contains no implementation details: docs/spec.md is the full specification.
---

# review-workspace — product overview

This guide describes **what** review-workspace is and **why** it exists. It does not say **how** anything is built: use the project's other skills for that. The full, authoritative specification (flows, data model, decisions) is `docs/spec.md`. Read it before building a feature, and keep it up to date when a decision changes.

review-workspace is a provisional name. The interface and the specification are in Brazilian Portuguese; code, comments, and skills are in English.

## In one sentence

review-workspace turns a change written by an AI coding agent into a step-by-step review script, ordered by dependency and explained by the user's own local AI, so a person can understand and judge a large change quickly.

## The problem

With agent-driven development, writing code stopped being the bottleneck; **reviewing** it is. A large diff read top to bottom, file by file (as in GitHub's pull request view), forces the reviewer to rebuild on their own the logical order of the change, the reason for each part, and what it affects.

## The proposal

1. The reviewer picks a local repository and a **source**: one branch against another, or a `.patch` file (a GitHub pull request comes in v2).
2. The panel analyzes the change statically and builds a **review script**: one **step** per changed symbol (function, method, struct, class, Vue component and template), in **dependency order**. If `B` uses `A`, `A` comes first. Tests come right after the symbol they test.
3. As soon as the script is ready, the AI compares the change with what was asked for in the agent's session. On each step, the reviewer decides what the AI looks at: when they ask (a button or the `e` key, with the model they pick), the user's local AI (Claude Code first) explains what every insertion and deletion does and why, sized to the change, and which conventions of the reviewed repository (its `AGENTS.md` and skills) the step breaks.
4. The reviewer makes a **decision** on each step (approve, request change, mark doubt/postpone, request revert), using keyboard shortcuts, a chat scoped to the step, and a global chat.
5. At the end of a **round**, change and revert requests go as one **batch** to the **same agent session** that wrote the code. The agent fixes the code and commits.
6. The next round shows only what changed since the last one, with each request marked as addressed or not addressed.

## Product principles

- **Deterministic order, AI narrative.** Static analysis (tree-sitter) orders the script; the AI explains it, it never decides the sequence.
- **The AI never edits during a review.** It reads and runs commands (such as tests), but every change goes through the batch. Code never shifts under the reviewer.
- **Intent is part of the review.** The prompt and plan behind the change are imported from the agent's session, to check that what was built is what was asked. The AI makes that comparison as soon as the script is ready.
- **The reviewed project's conventions are law.** The AI always reads the reviewed repository's `AGENTS.md`/`CLAUDE.md` and skills and flags violations.
- **Local and single-user.** Everything runs on the user's machine with their local AI CLIs; no third-party AI APIs, nothing published to external services (GitHub is read-only).
- **Only committed code is reviewed.** Uncommitted changes are left out, with a warning.

## Domain vocabulary

Use these terms consistently in code, interface, and conversation (Portuguese interface term in parentheses):

- **Repository** (*repositório*): a local git repository registered in the panel.
- **Source** (*origem*): where the change comes from: branch vs. branch, `.patch` file, or (v2) GitHub pull request.
- **Review** (*revisão*): the whole process of reviewing one change; has one or more rounds.
- **Round** (*rodada*): one review pass over a diff. Round 1 covers the whole change; later rounds cover only what changed since the previous one.
- **Part** (*parte*): an optional split of a large round, built from independent groups of the dependency graph.
- **Step** (*passo*): one unit of the review script, usually a changed **symbol**. Other kinds: hunk (change outside any symbol), cycle group, moved/renamed (collapsed), generated (collapsed).
- **Review script** (*roteiro*): the ordered list of steps of a round.
- **Decision** (*decisão*): approve (*aprovar*), request change (*pedir alteração*), doubt/postpone (*marcar dúvida/adiar*), request revert (*pedir reversão*).
- **Batch** (*lote*): the change and revert requests sent to the agent at the end of a round.
- **Agent session** (*sessão do agente*): the Claude Code session that produced the change (a `.jsonl` file under `~/.claude/projects/`); the panel suggests it and resumes it to send the batch.
- **Patch-only mode** (*modo só patch*): a review whose source is a `.patch` file, analyzed from the patch content alone.

## Scope

- **v1:** branch vs. branch and `.patch` sources; Rust, PHP, TypeScript, and Vue; symbol-level, dependency-ordered script; on-demand explanations with a reviewer-picked model; the four decisions; step and global chat; agent session suggestion and intent import; convention checks and a read-only skills tab; batch through Claude Code `--resume`; delta rounds; large-change parts and time estimates; keyboard shortcuts; history per repository.
- **v2:** GitHub pull requests (read-only), a terminal command to start a review, learning from repeated corrections (suggesting new skill or `AGENTS.md` rules), Codex and Gemini CLI adapters.
- **Out of scope for now:** risk scoring, multiple users or teams, mobile app, writing to GitHub, reviewing while the agent is still working.

Do not build v2 or out-of-scope items ahead of time, but avoid decisions that would close the door on them (for example, keep agent-specific code behind the agent adapter so Codex and Gemini can be added later).
