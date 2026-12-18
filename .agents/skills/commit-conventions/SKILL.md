---
name: commit-conventions
description: How work is branched and committed in the review-workspace project — every new implementation on its own branch (never commit directly to main), Conventional Commits with messages written in Brazilian Portuguese, a detailed body explaining what changed and why, atomic commits, and the checks to run before committing. Use it every time you start a new feature, fix, or any implementation, create or switch branches, create a commit, write or amend a commit message, decide what to stage, split work into several commits, or write a pull request title, even when the user only says "commita", "faz o commit", "commit this", or "salva isso no git".
---

# Commit conventions

Every commit in this project follows [Conventional Commits](https://www.conventionalcommits.org/), with the message written in **Brazilian Portuguese**. The history is the project's diary: someone reading `git log` months from now should understand what was built and why without opening the diff. Favor clarity and detail over brevity.

## Branches: never commit to `main`

`main` only receives work that is finished and reviewed, through a merge (usually a pull request). Nothing is ever committed directly to it. This keeps `main` always working and gives every change a place to be reviewed, tested, and discarded if needed. The only exception was the commit that created the repository.

- Start every new implementation (feature, fix, refactor, docs, anything) on its own branch, created from an up-to-date `main`:

  ```bash
  git switch main
  git switch -c feat/roteiro-de-revisao
  ```

- Name branches `<type>/<short-description>`: the type is the same Conventional Commits type the work will mostly use, and the description is short, lowercase kebab-case, without accents or spaces (e.g. `feat/roteiro-de-revisao`, `fix/ordem-dos-passos`, `docs/especificacao`).
- One branch per subject. Do not pile unrelated work onto an existing branch just because it is checked out; if the new work has nothing to do with the current branch, start a fresh one from `main`.
- Before any commit, check the current branch (`git branch --show-current`). If it is `main`, stop and create a branch first — uncommitted changes carry over to the new branch with `git switch -c`.

## Message format

```
<type>(<scope>): <summary>

<body>

<footer>
```

- **Header** (`<type>(<scope>): <summary>`): mandatory, one line, at most 72 characters.
- **Body**: expected for any change beyond the trivial. Separated from the header by a blank line.
- **Footer**: optional trailers (breaking changes, issue references, co-authors).

### Type

The type stays in English (it is the standard keyword that tools understand); everything after the colon is in Portuguese.

| Type | Use for |
|------|---------|
| `feat` | A new capability for the user or the application |
| `fix` | A bug fix |
| `refactor` | Code change that neither fixes a bug nor adds a feature |
| `perf` | A change that improves performance |
| `test` | Adding or adjusting tests only |
| `docs` | Documentation only (README, AGENTS.md, skills, comments) |
| `style` | Formatting with no behavior change (`cargo fmt`, `vp check --fix`) |
| `build` | Build system or dependencies (Cargo, npm, Vite) |
| `ci` | CI configuration (`.github/workflows`) |
| `chore` | Maintenance that fits nothing above (configs, renames of tooling, cleanup) |
| `revert` | Reverting a previous commit |

When a change could fit two types, pick the one that describes its main intent for someone reading the history. A feature that ships with its tests is `feat`, not `test`.

### Scope

Optional but encouraged. A short lowercase name for the area touched, matching names already used in the codebase or the product domain: `repositories`, `reviews`, `rounds`, `steps`, `analysis`, `agents`, `chat`, `frontend`, `db`, `skills`, `deps`. Omit the scope when the change is truly cross-cutting rather than inventing a vague one like `geral`.

### Summary

- Written in Portuguese, starting with a lowercase verb in the third person of the present tense, as if completing "Este commit…": `adiciona`, `corrige`, `remove`, `extrai`, `atualiza`, `migra`.
- Says **what** changes, specifically. `feat(analysis): adiciona ordenação dos passos por dependência` tells the story; `feat: ajustes` does not.
- No trailing period.
- Correct spelling with all accents (`não`, `função`, `página`). Never strip diacritics.

### Body

The body is where detail is welcome. Explain:

- **What** was implemented, in more depth than the summary — list the main pieces when there are several (bullets with `-` work well).
- **Why** it was done this way, when the reason is not obvious: the problem it solves, the alternative that was rejected, a constraint that shaped it.
- **Side effects** worth knowing: migrations to run, new environment variables, behavior that changed, follow-up work left for later.

Wrap lines at about 72 characters. Write for a teammate, not for the compiler: avoid restating the diff line by line.

### Footer

- `BREAKING CHANGE: <descrição>` when the change breaks existing behavior, data, or an API. Also add `!` after the type/scope in the header: `feat(api)!: ...`.
- `Refs #12` or `Closes #12` to link issues.
- `Co-Authored-By: ...` trailers when the commit was produced with an AI agent or a pair.

## Examples

A feature with full detail:

```
feat(analysis): adiciona ordenação dos passos por dependência

Monta o grafo de dependências entre os símbolos alterados e ordena o
roteiro para que o revisor veja cada função antes de quem a usa.

- Extrai os símbolos alterados de cada arquivo com tree-sitter
- Resolve chamadas entre símbolos pelo nome e pelos imports
- Agrupa ciclos (A usa B e B usa A) em um único passo

A resolução é heurística: chamadas dinâmicas e macros podem ficar
de fora, conforme registrado na especificação.
```

A bug fix that explains the cause:

```
fix(steps): corrige testes que apareciam antes do símbolo testado

O teste era posicionado pela ordem do arquivo, e não pelo símbolo
que cobre. Agora ele entra logo depois do último símbolo testado.
```

Small changes can be header-only:

```
style(frontend): formata páginas com vp check --fix
```

```
build(deps): atualiza laravel-rust para 0.4.1
```

A breaking change:

```
refactor(db)!: renomeia a tabela review_rounds para rounds

Alinha o nome da tabela ao vocabulário usado na especificação.

BREAKING CHANGE: bancos existentes precisam rodar a nova migration
antes de subir esta versão.
```

## One logical change per commit

Each commit should do one thing that can be understood, reviewed, and reverted on its own. If you need the word "e" to join two unrelated changes in the summary, they probably belong in separate commits.

- Stage files explicitly (`git add <paths>`) rather than `git add -A`, so unrelated work in progress — including the user's own uncommitted edits — never sneaks in. Run `git status` first and leave alone anything you did not change.
- Review what is about to be committed with `git diff --staged`; the message must describe exactly that diff, nothing more and nothing less.
- Keep generated or reformatted noise in its own `style`/`chore` commit so it does not bury a real change.
- Never commit secrets or local files: `.env`, credentials, `node_modules`, `target`, `public/build`. The `.gitignore` covers these; do not force them in.

## Before committing

Run the checks relevant to what changed, so every commit leaves the project in a working state:

- Rust: `cargo fmt`, `cargo clippy --all-targets`, `cargo test`.
- Frontend: `npm run check` and `npm run types:check`.

If a check fails and you still commit (for example, at the user's request), say so in the body.

## Writing the commit

Pass multi-line messages through a heredoc so the formatting and accents survive intact:

```bash
git commit -F - <<'EOF'
feat(repositories): adiciona cadastro de repositórios locais

Permite registrar um repositório git local pelo caminho no disco.
EOF
```

## For AI agents

- Commit only when the user asks. Creating commits on your own is not part of finishing a task.
- Never commit to `main`, even if the user asks for a quick commit while it is checked out: create a branch following the rules above and say which one you created. Never merge into `main` yourself; that is the user's call, through a pull request.
- Never push, amend published commits, or rewrite history without being asked.
- After committing, report the short hash and the header to the user, and mention any modified files you deliberately left out.
- Pull request titles follow the same header format (`<type>(<scope>): <summary>` in Portuguese), and the description expands on the body.
