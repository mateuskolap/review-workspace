# review-workspace

Painel web local para **revisão de código guiada por IA**. Ele transforma uma mudança feita por um agente de IA em um roteiro de revisão passo a passo, em ordem de dependência, com a explicação de cada inserção e deleção gerada pela sua IA local (Claude Code, e futuramente Codex e Gemini CLI). As correções pedidas durante a revisão voltam em lote para a mesma sessão do agente que escreveu o código.

Tudo roda na sua máquina, para um usuário só. Nada é publicado em serviços externos.

> Nome provisório. A primeira versão (v1) está implementada. A especificação completa, com o que vem depois, está em [`docs/spec.md`](docs/spec.md).

## Baixar e usar

Os [releases](https://github.com/mateuskolap/review-workspace/releases/latest) trazem o painel pronto, sem precisar de Rust nem de Node, como aplicativo desktop ou como um programa que o abre no navegador. Os dois usam os mesmos dados.

**Aplicativo desktop.** Baixe o instalador do seu sistema e abra o review-workspace pelo menu de programas. Fechar a janela encerra o painel e a IA, mesmo que ela esteja trabalhando.

| Sistema | Arquivo |
| --- | --- |
| Windows 10 e 11 (64 bits) | `windows-x86_64-instalador.exe` |
| macOS com Apple Silicon | `macos-arm64.dmg` |
| macOS com processador Intel | `macos-x86_64.dmg` |
| Ubuntu 22.04, Debian 12 e mais novos | `linux-x86_64.deb` |
| Fedora e outros com RPM | `linux-x86_64.rpm` |

**No navegador.** Baixe o arquivo do seu sistema, extraia-o inteiro e abra o `review-workspace` da pasta extraída. O programa não funciona de dentro do arquivo compactado nem fora dessa pasta.

| Sistema | Arquivo |
| --- | --- |
| Windows 10 e 11 (64 bits) | `windows-x86_64.zip` |
| macOS com Apple Silicon | `macos-arm64.tar.gz` |
| macOS com processador Intel | `macos-x86_64.tar.gz` |
| Linux x86_64 (glibc 2.35 ou mais nova) | `linux-x86_64.tar.gz` |

É preciso ter o Git e o Claude Code (2.1.337 ou mais novo, autenticado). O `LEIAME.md` do pacote diz onde ficam os dados e o que fazer se o sistema bloquear o programa, que não tem assinatura digital.

## Stack

- [Laravel for Rust](https://laravel.com/rust/docs) (beta 0.x)
- Inertia + React 19 + TypeScript + Tailwind (Vite Plus), com os componentes da biblioteca [Liquid Glass](https://liquidglass.onemorethink.dev/docs)
- SQLite

## Requisitos para desenvolver

- Rust 1.99+
- Node.js (LTS)
- Git
- CLI do `laravel` (opcional; sem ela, use `cargo run -- <comando>`)
- Claude Code 2.1.337 ou mais novo, instalado e autenticado
- Para revisar: um repositório git local com código em Rust, PHP, TypeScript, JavaScript ou Vue (as outras linguagens aparecem em blocos, sem separação por símbolo)

## Primeiros passos

```sh
cp .env.example .env      # se ainda não existir
laravel key:generate      # só se o APP_KEY estiver vazio
npm install
laravel migrate           # cria storage/app/database.sqlite
npm run dev               # servidor, fila e Vite
```

O painel fica em http://127.0.0.1:8000. Depois de atualizar o código, rode `laravel migrate` de novo.

A página **Diagnóstico** mostra se o Claude Code foi encontrado e faz uma execução de teste. O caminho do `claude`, o número de execuções simultâneas e os limites de tempo se configuram no `.env` (`CLAUDE_BINARY` e as variáveis `AGENT_*`).

## Como usar

1. **Cadastre um repositório** em Repositórios, pela pasta dele no disco.
2. **Abra uma revisão** (`n` na página inicial ou na do repositório), de uma branch contra outra ou de um arquivo `.patch`. Só entra o que está commitado. Confirme a sessão do Claude Code que fez a mudança: dela vêm os pedidos e o plano, e é para ela que as correções voltam.
3. **Percorra o roteiro.** Cada passo é um símbolo alterado, e o que é usado vem antes de quem usa. Se a mudança for grande, o painel propõe dividi-la em partes.
4. **Decida cada passo:** aprovar, pedir alteração, marcar dúvida ou pedir reversão. Se precisar, peça a explicação do passo, que também aponta as convenções do repositório que ele descumpre, ou converse com a IA sobre o passo ou a revisão inteira. Durante a revisão, ela lê e roda comandos, mas não tem as ferramentas de edição.
5. **Feche a rodada.** Os pedidos viram um lote, que você pode editar antes de enviar à sessão do agente. Ele corrige e commita na pasta em que a branch está em checkout. Numa revisão de `.patch`, ou sem sessão, copie o lote e leve-o ao agente.
6. **Revise a rodada seguinte,** que mostra só o que mudou e diz se cada pedido foi atendido. Fechar uma rodada sem pedidos conclui a revisão.

Dá para parar a qualquer momento: "Continuar a revisão" volta ao último passo aberto. O **histórico** de um repositório, aberto pelo nome dele em Repositórios, guarda as revisões com as rodadas, as decisões, os pedidos e as conversas, e tem uma busca.

### Atalhos principais

| Tecla | O que faz |
| --- | --- |
| `j` / `k` | Próximo passo / passo anterior |
| `u` | Próximo passo pendente |
| `a` / `c` / `d` / `r` | Aprovar / pedir alteração / marcar dúvida / pedir reversão |
| `e` | Pedir a explicação do passo |
| `/` / `g` | Conversar sobre o passo / sobre a revisão |
| `n` / `p` | Próxima mudança do passo / mudança anterior |
| `f` | Código em tela cheia |
| `Ctrl+K` | Ir para outra página |
| `?` | Todos os atalhos da página |

## Comandos úteis

| Comando | O que faz |
| --- | --- |
| `cargo test` | Testes |
| `cargo clippy --all-targets` / `cargo fmt` | Lint e formatação do Rust |
| `npm run types:check` | Typecheck do frontend |
| `npm run check` / `npm run check:fix` | Lint e formatação do frontend |
| `npm run build` | Build dos assets |

### Aplicativo desktop

O aplicativo é o crate de `desktop/`, uma janela em Tauri sobre o pacote do painel. Para compilá-lo no Linux, instale antes `libwebkit2gtk-4.1-dev` e `rpm`.

```sh
npm run build
cargo build --release --bins --target x86_64-unknown-linux-gnu
node scripts/package.mjs x86_64-unknown-linux-gnu linux-x86_64   # o pacote, em dist/
node scripts/desktop.mjs x86_64-unknown-linux-gnu linux-x86_64   # os instaladores, em volta dele
```

Se o seu usuário tiver um UID com mais de 6 dígitos, como os de um domínio, rode o último comando com `fakeroot`: sem ele, o `.deb` sai inválido.

## Lançar uma versão

1. Num PR, mude a `version` do `Cargo.toml` (e o `Cargo.lock`) e escreva as novidades em [`docs/release-notes.md`](docs/release-notes.md). O CI monta e experimenta os pacotes de cada sistema, que ficam nos artefatos da execução.
2. Depois do merge, crie a tag `v<versão>` na `main` e envie-a. O workflow `Release` publica os pacotes.

## Para agentes de IA

As convenções do projeto estão em [`AGENTS.md`](AGENTS.md), e as skills em `.agents/skills/` (também visíveis para o Claude Code via `.claude/skills`).
