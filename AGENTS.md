# review-workspace

review-workspace is a local, single-user web panel for **AI-guided code review**. It turns a change written by an AI coding agent into a step-by-step review script, ordered by dependency, with the user's local AI (Claude Code first) explaining every insertion and deletion. The reviewer decides on each step, chats with the AI, and sends corrections back as one batch to the same agent session. Read the `review-workspace-overview` skill for the product, and `docs/spec.md` for the full specification, before building any feature.

It is a full-stack Laravel for Rust application with an Inertia + React 19 + TypeScript + Tailwind frontend, whose visual components come from the Liquid Glass library, and a SQLite database.

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/handlers/` — Request handlers organized by resource.
- `src/http/middleware/` — Application middleware (including `HandleInertiaRequests`).
- `src/models/` — Database models and factories.
- `src/config/` — Application configuration structs.
- `src/console/` — Console commands.
- `src/events/` & `src/listeners/` — Application events and listeners.
- `src/analysis/` — Static analysis of a round's diff into review steps (a `Language` per supported language).
- `src/git/` — Read-only access to the reviewed repositories (branches, snapshots, diffs, files at a commit).
- `src/conventions/` — The reviewed repository's own instructions, skills, and commands, read at the reviewed commit.
- `src/explanations/` — The AI's explanations of the steps, with the check against those conventions.
- `src/chat/` — The reviewer's conversations with the AI, about a step or the whole review.
- `src/batch/` — The end of a round: its requests as one batch for the agent's own session, the only work that may edit the reviewed code.
- `src/requests/` — What became of the requests in the later rounds: the AI's check of each one, and the reviewer's last word.
- `src/parts/` — Dividing a large round into parts by its dependency graph, with the titles the AI gives them.
- `src/launcher.rs` — The program the downloadable package starts: data folder, migrations, server, and queue worker together.
- `desktop/` — The desktop app (Tauri): the panel in a window of its own, over the launcher. A separate crate, because it needs the system's webview libraries to build (`libwebkit2gtk-4.1-dev` on Linux). Its `fmt` and `clippy` run from its own folder.
- `src/jobs/` — Queued jobs, such as the analysis of a round.
- `database/migrations/` — Database migrations.
- `resources/js/pages/` — Inertia React page components.
- `resources/js/components/liquid-glass/` — The Liquid Glass kit, copied verbatim from its repository. Never edit it: customize through what it exports, with the intensity set in `resources/js/glass.ts`.
- `tests/` — Feature and direct component tests (`#[laravel::test]`).
- `docs/spec.md` — Product specification: scope, flows, data model, and the decision log. Update it whenever a decision changes.
- `scripts/` — Builds the downloadable package of each system (`package.mjs`) and tries it (`smoke-test.mjs`), then the installers of the desktop app around it (`desktop.mjs`, `smoke-desktop.mjs`), as the `Release` workflow does.
- `docs/release-notes.md` — The notes of the next release, published with it.
- `docs/roadmap.md` — Implementation roadmap: v1 split into sequential tasks (T00–T19), the protocol every task agent follows, and the status table. When asked to execute a task, follow its protocol and do only that task.

## Commands

- Run the app in development (server, queue worker, and Vite): `npm run dev`
- Run tests: `cargo test` (filter by name, e.g. `cargo test reviews`)
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Lint Rust: `cargo clippy --all-targets`
- Format Rust: `cargo fmt`
- Typecheck frontend: `npm run types:check`
- Lint/format frontend: `npm run check` / `npm run check:fix`
- Build frontend assets: `npm run build`

## Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Follow `docs/spec.md`. When an implementation needs a decision the spec does not cover, or contradicts it, ask the user and record the outcome in the spec's decision log instead of choosing silently.
- Respect the product principles in `review-workspace-overview`. Two of them shape the code directly: the review script's order comes from static analysis, never from the AI, and AI tasks run during a review never get file-editing permissions (only the batch sent to the agent session may edit).
- Keep everything agent-specific (Claude Code CLI flags, session file formats, resume) behind the agent adapter, so Codex and Gemini CLI can be added later without touching the rest of the app.
- The panel runs on Windows, macOS, and Linux. Keep what depends on the system behind `cfg`, and don't assume `/` in paths of the disk.
- Run external programs (`claude`, `git`, test commands) through the framework's `process` module with arguments passed as an array, never through a shell string built from user input.
- The interface copy is in Brazilian Portuguese with correct accents. Code identifiers, comments (`//`, `///`, `//!`, and comments in TypeScript, CSS, and migrations), and skills are in English.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Use `process::fake()` instead of running real agent CLIs in tests. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `review-workspace-overview` — What review-workspace is, the review flow, product principles, domain vocabulary, and v1/v2 scope (no implementation details).
- `commit-conventions` — One branch per implementation (never commit to `main`), Conventional Commits with Portuguese messages, detailed bodies, atomic commits, and pre-commit checks.
- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `inertia-frontend` — Building Inertia v3 + React 19 + TypeScript pages, forms, shared props, Liquid Glass components, and Vite Plus assets.
- `upgrading-laravel-rust` — Upgrading `laravel-rust` to the latest release and applying applicable changes from the bundled `docs/upgrade.md`.
