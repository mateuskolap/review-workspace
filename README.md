# review-workspace

Painel web local para **revisão de código guiada por IA**. Ele transforma uma mudança feita por um agente de IA em um roteiro de revisão passo a passo, em ordem de dependência, com a explicação de cada inserção e deleção gerada pela sua IA local (Claude Code, e futuramente Codex e Gemini CLI). As correções pedidas durante a revisão voltam em lote para a mesma sessão do agente que escreveu o código.

> Nome provisório. Projeto em fase inicial: a especificação completa está em [`docs/spec.md`](docs/spec.md).

## Stack

- [Laravel for Rust](https://laravel.com/rust/docs) (beta 0.x)
- Inertia + Vue 3 + TypeScript + Tailwind (Vite Plus)
- SQLite

## Requisitos

- Rust 1.99+
- Node.js (LTS)
- Git
- CLI do `laravel` (opcional; sem ela, use `cargo run -- <comando>`)
- Claude Code instalado e autenticado

## Primeiros passos

```sh
cp .env.example .env      # se ainda não existir
laravel key:generate      # só se o APP_KEY estiver vazio
npm install
laravel migrate           # cria storage/app/database.sqlite
npm run dev               # servidor, fila e Vite
```

O painel fica em http://127.0.0.1:8000.

## Comandos úteis

| Comando | O que faz |
| --- | --- |
| `cargo test` | Testes |
| `cargo clippy --all-targets` / `cargo fmt` | Lint e formatação do Rust |
| `npm run types:check` | Typecheck do frontend |
| `npm run check` / `npm run check:fix` | Lint e formatação do frontend |
| `npm run build` | Build dos assets |

## Para agentes de IA

As convenções do projeto estão em [`AGENTS.md`](AGENTS.md), e as skills em `.agents/skills/` (também visíveis para o Claude Code via `.claude/skills`).
