# review-workspace — Roteiro de implementação

Este roteiro divide a v1 da [especificação](spec.md) em tarefas pequenas e sequenciais. **Cada tarefa é executada por um agente diferente**, que faz a sua parte, entrega um pull request e para. Quando o usuário faz o merge, um novo agente começa a próxima tarefa.

A ordem segue uma **fatia vertical primeiro**: a Fase 1 chega a um fluxo mínimo de ponta a ponta (repositório → diff → roteiro → decisões) sem IA. A partir daí, o próprio painel pode ser usado para revisar os PRs das tarefas seguintes, e as fases seguintes enriquecem esse fluxo.

## Como iniciar um agente

Abra uma sessão nova do agente na raiz do repositório e envie:

```
Leia docs/roadmap.md e execute a tarefa TXX, seguindo o protocolo do roteiro. Faça apenas essa tarefa.
```

## Protocolo do agente

Todo agente que executa uma tarefa deste roteiro segue estes passos, nesta ordem.

### 1. Antes de escrever código

1. Leia `AGENTS.md`, a skill `review-workspace-overview` e as seções da `docs/spec.md` indicadas na tarefa.
2. Confira na **tabela de status** que todas as dependências da tarefa estão concluídas e que a `main` local está atualizada (`git switch main && git pull`). Se alguma dependência não estiver concluída, **pare e avise o usuário**.
3. Leia as **notas de entrega** dos PRs das tarefas de que esta depende (`gh pr view <número>`). Elas registram decisões e desvios que não estão na especificação.
4. Carregue as skills listadas na tarefa antes de mexer nas áreas que elas cobrem.
5. Crie a branch da tarefa a partir da `main`, com o nome indicado na tarefa.

### 2. Durante a tarefa

- **Faça só o que está no escopo da tarefa.** Itens listados em "Fora do escopo" pertencem a outras tarefas: não os antecipe, nem "de leve". Se perceber que algo de fora é indispensável para concluir, pare e pergunte ao usuário.
- **Não invente decisões de produto.** Se a especificação não cobre algo de que a tarefa precisa, ou se contradiz o que você encontrou, pergunte ao usuário. Registre a resposta no registro de decisões da `docs/spec.md` (seção 15) no mesmo PR.
- Decisões **técnicas** internas (nomes de módulos, estrutura de funções, escolha entre duas crates equivalentes) são suas: registre as relevantes nas notas de entrega.
- Siga as convenções do `AGENTS.md`, em especial:
  - a ordem do roteiro vem da análise estática, nunca da IA;
  - tarefas de IA durante a revisão nunca têm permissão de edição;
  - o que é específico de cada agente fica atrás do adapter;
  - processos externos rodam pelo módulo `process`, com argumentos em array;
  - nos testes, `process::fake()`, nunca o `claude` de verdade;
  - interface em português com acentos; código, comentários e skills em inglês.
- Escreva testes para o comportamento entregue, conforme a skill `testing-laravel-rust-apps`.

### 3. Ao terminar

1. Rode todas as checagens e corrija o que falhar:
   - `cargo fmt`
   - `cargo clippy --all-targets -- -D warnings`
   - `cargo test`
   - `npm run check`
   - `npm run types:check`
   - `npm run build`
2. Confira cada **critério de aceite** da tarefa. Para mudanças de interface, rode o app (`npm run dev`) e verifique a tela de fato.
3. Atualize neste arquivo a linha da tarefa na **tabela de status** para `em revisão`, com o número do PR. Se a tarefa mudou alguma decisão, atualize também a `docs/spec.md`.
4. Faça os commits seguindo a skill `commit-conventions`: commits atômicos, em português, com corpo detalhado.
5. Faça o push da branch e abra o PR com `gh pr create`. O título segue o formato do commit principal. A descrição contém:
   - **Resumo:** o que foi entregue;
   - **Critérios de aceite:** cada um marcado, com como foi verificado;
   - **Notas de entrega:** decisões técnicas tomadas, desvios da especificação (com o motivo), limitações conhecidas e o que a próxima tarefa precisa saber;
   - **Como testar manualmente:** passos curtos.
6. **Pare.** Informe ao usuário o link do PR e um resumo de uma linha. Não faça o merge, não comece a próxima tarefa.

Este protocolo autoriza o push da branch da tarefa e a abertura do PR. Nada além disso: nunca faça push na `main`, merge, nem reescreva histórico publicado.

### Se algo der errado

- **Checagem que não passa e que você não consegue resolver:** não abra o PR como se estivesse pronto. Abra como rascunho (`gh pr create --draft`), explique o problema nas notas de entrega e avise o usuário.
- **Tarefa maior que o esperado:** entregue uma parte coerente, liste o que faltou nas notas de entrega e avise o usuário, que decide se cria uma tarefa complementar.

## Tabela de status

Status possíveis: `pendente`, `em andamento`, `em revisão` (PR aberto), `concluída` (PR mergeado). Quem marca `concluída` é o usuário, ou o agente da tarefa seguinte, ao confirmar que o PR anterior foi mergeado.

| ID | Tarefa | Depende de | Status | PR |
| --- | --- | --- | --- | --- |
| T00 | Repositório remoto no GitHub | — | concluída | — |
| T01 | Layout base do painel e atalhos de teclado | T00 | concluída | #2 |
| T02 | Cadastro de repositórios locais | T01 | concluída | #3 |
| T03 | Nova revisão: origem branch contra branch e snapshot | T02 | concluída | #4 |
| T04 | Análise estática: símbolos de Rust e criação dos passos | T03 | concluída | #5 |
| T05 | Tela de revisão: três colunas, diff e decisões | T04 | concluída | #6 |
| T06 | Grafo de dependências e ordenação do roteiro | T05 | concluída | #10 |
| T07 | Linguagens PHP e TypeScript | T06 | concluída | #13 |
| T08 | Componentes Vue (`<script>`, `<template>`, `<style>`) | T07 | concluída | #14 |
| T09 | Movidos, gerados, deleções e navegação por referências | T06 | concluída | #15 |
| T10 | Adapter de agente e Claude Code | T05 | concluída | #16 |
| T11 | Explicações sob demanda e tempo real (SSE) | T10 | concluída | #17 |
| T12 | Chat do passo e chat global | T11 | concluída | #18 |
| T13 | Sessão do agente: sugestão, intenção e aderência | T11 | concluída | #23 |
| T14 | Convenções do projeto e aba de skills | T13 | concluída | #24 |
| T15 | Fechamento da rodada e envio do lote | T12, T13 | concluída | #25 |
| T16 | Rodadas seguintes: delta e pedidos atendidos | T15 | concluída | #26 |
| T17 | Origem `.patch` (modo só patch) | T16, T08 | concluída | #27 |
| T18 | Mudanças grandes: estimativa e divisão em partes | T16 | concluída | #28 |
| T19 | Histórico por repositório e acabamento da v1 | T14, T17, T18 | em revisão | #29 |

As dependências permitem alguma flexibilidade de ordem: T07–T09 e T10–T11 só dependem do núcleo. Ainda assim, **execute uma tarefa por vez, na ordem da tabela**, salvo instrução do usuário.

## Convenções que atravessam as tarefas

- **Modelo de dados:** a seção 13 da especificação é a referência. Cada tarefa cria só as tabelas e colunas de que precisa, com `laravel make:migration`, e as seguintes acrescentam colunas por novas migrations (nunca editando migrations já mergeadas).
- **Organização do código:** o domínio da revisão fica em módulos próprios em `src/`, separados dos handlers HTTP. Sugestão, a confirmar com a estrutura existente quando a tarefa começar:
  - `src/git/` para acesso ao git;
  - `src/analysis/` para análise estática e roteiro;
  - `src/agents/` para o adapter e o Claude Code;
  - `src/actions/` para as ações de domínio usadas pelos handlers.
- **Interface:** Inertia + React 19 com componentes de função em TypeScript (`.tsx`). Componentes reutilizáveis em `resources/js/components/` (os de vidro vêm da biblioteca Liquid Glass, em `resources/js/components/liquid-glass/`, que não se edita) e hooks em `resources/js/hooks/`.
- **Sem login na v1:** o painel é local, de usuário único, e o servidor escuta só em `127.0.0.1`. Não implemente autenticação, salvo pedido do usuário.
- **Revisar com o próprio painel:** a partir da T05, o usuário pode revisar os PRs seguintes no review-workspace (origem: branch da tarefa contra `main`). Problemas de usabilidade encontrados assim viram tarefas novas, decididas pelo usuário, e não ajustes feitos por conta própria dentro de outra tarefa.

---

## Fase 0 — Preparação

### T00 — Repositório remoto no GitHub

**Executor:** usuário, ou um agente com autorização explícita do usuário para criar o repositório.

- Criar o repositório no GitHub (privado, salvo decisão em contrário), configurar o `origin` e fazer o push da `main`.
- Opcional: proteger a `main` contra push direto.

**Aceite:** `git remote -v` mostra o `origin`, a `main` está no GitHub e `gh pr create` funciona a partir de uma branch.

---

## Fase 1 — Fatia vertical sem IA

Ao fim desta fase, o usuário cadastra um repositório, abre uma revisão de uma branch contra outra, percorre o roteiro de passos de Rust e decide cada passo pelo teclado. Ainda não há IA, ordem por dependência nem outras linguagens.

### T01 — Layout base do painel e atalhos de teclado

- **Branch:** `feat/layout-base`
- **Especificação:** seções 3, 9 e 9.1
- **Skills:** `inertia-frontend`, `writing-laravel-rust-apps`

**Objetivo:** dar ao painel uma estrutura de navegação e a infraestrutura de atalhos que as próximas telas vão usar.

**Escopo:**
- Layout persistente do Inertia, com navegação lateral (Repositórios, Revisões) e área de conteúdo. As páginas ainda podem estar vazias.
- Substituir a página `Welcome` por uma página inicial do painel. Remover o handler e o teste do welcome e criar o equivalente da nova página.
- Identidade visual base: tokens do Tailwind (cores, tipografia, espaçamento) num estilo sóbrio, voltado para leitura de código, com tema escuro e claro seguindo o sistema.
- Composable de atalhos de teclado: registrar atalhos por página, ignorar quando o foco está em campo de texto, e um modal `?` que lista os atalhos ativos.
- Componentes base reutilizáveis (botão, campo, modal, estado vazio), só os que esta tarefa usa.

**Fora do escopo:** qualquer funcionalidade de repositório ou revisão; os atalhos específicos de revisão (vêm na T05).

**Aceite:**
- [ ] A navegação funciona entre as páginas (mesmo vazias) sem recarregar a página inteira.
- [ ] `?` abre e fecha o modal de atalhos; atalhos não disparam enquanto se digita num campo.
- [ ] Os temas claro e escuro funcionam.
- [ ] Testes de feature cobrem a renderização da página inicial.

### T02 — Cadastro de repositórios locais

- **Branch:** `feat/repositorios`
- **Especificação:** seções 6 (Repositório) e 13 (`repositories`)
- **Skills:** `database-and-models`, `validation-and-input`, `inertia-frontend`, `testing-laravel-rust-apps`

**Objetivo:** permitir cadastrar, listar, editar e remover repositórios git locais.

**Escopo:**
- Migration e model `Repository` (`name`, `path`, `default_branch`, `settings` JSON com padrão vazio).
- Validação do caminho: precisa existir, ser absoluto e ser um repositório git. Use a crate `gix` e isole o acesso ao git em `src/git/`.
- Ao cadastrar, sugerir o nome (nome da pasta) e a branch padrão (detectada pelo `origin/HEAD` ou, sem ele, `main`/`master`).
- Caminhos duplicados não são aceitos.
- Páginas: lista, cadastro, edição e remoção com confirmação. Remover um repositório nunca toca nos arquivos do disco.

**Fora do escopo:** revisões; a configuração dos limites de mudanças grandes (vem na T18).

**Aceite:**
- [ ] Cadastrar um caminho válido cria o repositório com nome e branch padrão sugeridos.
- [ ] Caminho inexistente, relativo, sem git ou duplicado é rejeitado com mensagem clara em português.
- [ ] Remover pede confirmação e não altera nada no disco.
- [ ] Testes cobrem cadastro válido e cada rejeição (use um repositório git temporário criado no teste).

### T03 — Nova revisão: origem branch contra branch e snapshot

- **Branch:** `feat/nova-revisao`
- **Especificação:** seções 6, 7 (passos 1 e 2), 11 (só o conceito de rodada) e 13 (`reviews`, `review_rounds`)
- **Skills:** `database-and-models`, `validation-and-input`, `queues-and-workflows`, `inertia-frontend`, `testing-laravel-rust-apps`

**Objetivo:** abrir uma revisão de uma branch contra outra, guardando um snapshot imutável do diff.

**Escopo:**
- Migrations e models `Review` e `ReviewRound` (rodada 1). Só as colunas que esta tarefa usa; `source_type` já aceita os valores futuros.
- Formulário de nova revisão: repositório, branch base (padrão: a branch padrão do repositório) e branch de origem, listadas pelo `gix`.
- Snapshot: guardar os commits (`base_ref` = merge-base, `head_ref` = ponta da branch de origem) e o diff entre eles. **Só commits**; o working tree é ignorado.
- Aviso de alterações não commitadas: listar os arquivos e guardar em `uncommitted_files`. Mostrar o aviso na revisão.
- Página da revisão (provisória): metadados, aviso de não commitados e lista de arquivos alterados, com contagem de linhas. O roteiro de passos vem na T04.
- Lista de revisões do painel (aberta / concluída), por repositório.

**Fora do escopo:** análise de símbolos e passos (T04); sessão do agente (T13); origem `.patch` (T17).

**Aceite:**
- [ ] Criar uma revisão grava `base_ref`/`head_ref` e o diff. Novos commits na branch depois disso não alteram a revisão.
- [ ] Alterações não commitadas geram o aviso e não aparecem no diff.
- [ ] Branches iguais, ou sem diferença entre si, são rejeitadas com mensagem clara.
- [ ] Testes com repositório git temporário cobrem snapshot, aviso e rejeições.

### T04 — Análise estática: símbolos de Rust e criação dos passos

- **Branch:** `feat/analise-rust`
- **Especificação:** seções 7 (passo 3, itens 1–3 e 7), 8.1 (tipos "símbolo", "bloco" e "gerado") e 13 (`steps`)
- **Skills:** `database-and-models`, `queues-and-workflows`, `testing-laravel-rust-apps`

**Objetivo:** transformar o diff de uma rodada em passos, com Rust analisado por símbolo.

**Escopo:**
- Módulo `src/analysis/` com tree-sitter (`tree-sitter`, `tree-sitter-rust`). Analise a versão antiga e a nova de cada arquivo alterado, lidas do git pelos commits do snapshot.
- Associar cada hunk ao símbolo que o contém: `fn`, método em `impl`, `struct`, `enum`, `trait`, `impl` e `mod` inline. Símbolo criado, alterado ou removido gera um passo com o `change_type` correspondente.
- Hunks fora de qualquer símbolo e arquivos de linguagens ainda não suportadas viram passos do tipo **bloco**.
- Arquivos gerados (lockfiles, `public/build`, arquivos marcados como gerados no `.gitattributes`) viram passos do tipo **gerado**.
- A análise roda num job da fila, com a rodada em `analyzing` até terminar. A página da revisão acompanha o status por polling do Inertia (o SSE vem na T11).
- Ordem provisória dos passos: arquivo e posição no arquivo (a ordem por dependência vem na T06).
- Desenhar a análise com uma interface por linguagem, para que PHP, TypeScript e Vue (T07, T08) entrem sem reescrever o núcleo.

**Fora do escopo:** grafo e ordenação por dependência (T06); outras linguagens (T07, T08); detecção de movidos (T09).

**Aceite:**
- [ ] Um diff de Rust com funções novas, alteradas e removidas gera um passo por símbolo, com o diff só daquele símbolo.
- [ ] Alterações fora de símbolos e em arquivos de outras linguagens viram passos do tipo bloco; lockfiles viram passos do tipo gerado.
- [ ] Testes unitários da análise com fixtures de código Rust (antes/depois), e um teste do job de ponta a ponta.

### T05 — Tela de revisão: três colunas, diff e decisões

- **Branch:** `feat/tela-de-revisao`
- **Especificação:** seções 6 (Decisão), 9, 9.1 e 12.1 (só o registro do tempo por passo)
- **Skills:** `inertia-frontend`, `validation-and-input`, `database-and-models`, `testing-laravel-rust-apps`

**Objetivo:** permitir revisar o roteiro inteiro, passo a passo, e decidir cada passo.

**Escopo:**
- Tela em três colunas:
  - **esquerda:** roteiro com o estado de cada passo e o progresso da rodada;
  - **centro:** diff do passo, com realce de sintaxe (sugestão: Shiki) e passos do tipo gerado recolhidos;
  - **direita:** área reservada para a explicação e o chat, por enquanto com um estado vazio voltado ao usuário (por exemplo, "Sem explicação disponível"), sem mencionar tarefas futuras.
- As quatro decisões: aprovar, pedir alteração (com texto), marcar dúvida/adiar e pedir reversão (com texto opcional). Pedidos de alteração e reversão gravam registros em `change_requests` com status `pending`.
- Decisão pode ser desfeita ou trocada enquanto a rodada está aberta.
- Atalhos da seção 9.1 que não dependem de IA: `j`, `k`, `a`, `c`, `d`, `r`, `u`, `?`. Os de chat (`/`, `g`) vêm na T12.
- Registrar o tempo gasto em cada passo (`time_spent_seconds`), contando só enquanto a aba está visível.
- A URL reflete o passo atual, para que recarregar a página volte ao mesmo ponto.

**Fora do escopo:** explicações e chat (T11, T12); fechamento da rodada e lote (T15); "quem chama / quem é chamado" (T09).

**Aceite:**
- [ ] É possível percorrer e decidir uma revisão inteira só pelo teclado.
- [ ] Decisões e pedidos persistem ao recarregar a página.
- [ ] O progresso da rodada reflete as decisões.
- [ ] Testes de feature cobrem cada decisão, a troca de decisão e a validação do texto obrigatório.

**Marco:** a partir daqui, o usuário pode revisar os PRs das próximas tarefas no próprio painel.

---

## Fase 2 — Roteiro completo

### T06 — Grafo de dependências e ordenação do roteiro

- **Branch:** `feat/ordem-por-dependencia`
- **Especificação:** seções 3 (princípio 1), 8.2, 8.5 e 13 (`step_dependencies`)
- **Skills:** `database-and-models`, `testing-laravel-rust-apps`

**Escopo:**
- Grafo de dependências entre os símbolos alterados (sugestão: `petgraph`). A resolução é heurística: nome do símbolo, `use`, caminho de módulo e `self`/`Self`.
- Ordenação topológica: o que é usado vem antes de quem usa. Empate: arquivo e posição.
- Componentes fortemente conexos viram um passo do tipo **grupo cíclico**, com nota sobre o ciclo.
- Testes (`#[test]`, `#[laravel::test]`, `mod tests`, arquivos em `tests/`) vão logo depois do último símbolo que testam (`tests_step_id`). Teste sem alvo identificado vai para o fim.
- A interface de linguagem da T04 passa a expor definições e referências, que outras linguagens implementarão.
- Exibir no roteiro a indicação "depende de" de cada passo.

**Fora do escopo:** outras linguagens; language servers.

**Aceite:**
- [ ] Em um diff onde `b()` chama `a()`, ambas alteradas, `a` aparece antes de `b`.
- [ ] Um ciclo vira um único passo de grupo cíclico.
- [ ] Cada teste aparece logo depois do símbolo testado.
- [ ] Testes unitários cobrem ordenação, ciclos, testes e empates.

### T07 — Linguagens PHP e TypeScript

- **Branch:** `feat/analise-php-typescript`
- **Especificação:** seções 8.1, 8.2 e 8.5
- **Skills:** `testing-laravel-rust-apps`

**Escopo:**
- Implementar a interface de linguagem para PHP (`tree-sitter-php`) e TypeScript/TSX (`tree-sitter-typescript`): símbolos, definições, referências e testes.
- PHP: funções, classes, métodos, traits, interfaces, enums; resolução por `use`, namespace e `$this->`/`self::`/`static::`. Testes: PHPUnit/Pest (`tests/`, `*Test.php`, `test()`/`it()`).
- TypeScript: funções, classes, métodos, interfaces, types, enums e `const` com arrow functions exportadas; resolução por `import`. Testes: `*.test.ts`/`*.spec.ts`, `describe`/`it`/`test`.
- Arquivos `.js`/`.jsx` usam a mesma implementação, se a gramática permitir sem esforço extra; senão, ficam como bloco e isso vai para as notas de entrega.

**Fora do escopo:** Vue (T08).

**Aceite:**
- [ ] Fixtures de PHP e TypeScript geram passos por símbolo, ordenados por dependência e com testes encaixados.
- [ ] Testes unitários por linguagem.

### T08 — Componentes Vue

- **Branch:** `feat/analise-vue`
- **Especificação:** seções 8.1 e 8.3
- **Skills:** `testing-laravel-rust-apps`

**Escopo:**
- Separar os blocos do SFC (`<script>`/`<script setup>`, `<template>`, `<style>`). As crates de gramática Vue para tree-sitter são imaturas (versões 0.0.x): avalie-as, mas a alternativa recomendada é `tree-sitter-html` para separar os blocos e o template, e a implementação de TypeScript (T07) para o script.
- Símbolos do script: funções, `computed`, `watch`, composables, `defineProps`/`defineEmits`.
- O template de um componente alterado vira um passo "template de `X`", que depende dos símbolos do script que usa e dos componentes filhos que renderiza (resolvidos pelos imports).
- Mudança de props/emits de um filho coloca os templates que o usam depois dele no roteiro. A verificação de compatibilidade pela IA fica para a T11, que deve receber esse contexto.
- `<style>` alterado vira passo do tipo bloco.

**Aceite:**
- [ ] Um diff com componente pai e filho alterados gera os passos na ordem: script do filho → template do filho → script do pai → template do pai, respeitando as dependências.
- [ ] Testes unitários com fixtures `.vue`.

### T09 — Movidos, gerados, deleções e navegação por referências

- **Branch:** `feat/movidos-e-referencias`
- **Especificação:** seções 8.1 (movido/renomeado), 8.6 e 9 (coluna central)
- **Skills:** `inertia-frontend`, `testing-laravel-rust-apps`

**Escopo:**
- Detectar símbolos movidos ou renomeados sem alteração de corpo (comparação do corpo normalizado). Viram passos recolhidos, em uma linha.
- Movido **com** alteração: um passo de símbolo comum, com nota de que também mudou de lugar.
- Deleções: buscar no código do `head_ref` referências restantes ao símbolo removido e mostrar um alerta no passo.
- Na coluna central, "quem chama" e "quem é chamado" do símbolo do passo, incluindo símbolos não alterados (lidos do `head_ref`), com navegação para o passo correspondente quando existir.

**Aceite:**
- [ ] Uma função movida de arquivo sem mudança aparece recolhida.
- [ ] A remoção de uma função ainda referenciada gera o alerta com os locais.
- [ ] "Quem chama / quem é chamado" funcionam para Rust, PHP, TypeScript e Vue (as linguagens já entregues).

---

## Fase 3 — IA

### T10 — Adapter de agente e Claude Code

- **Branch:** `feat/adapter-claude-code`
- **Especificação:** seções 3, 10.1, 10.2 e 13 (`agent_runs`)
- **Skills:** `queues-and-workflows`, `database-and-models`, `testing-laravel-rust-apps`

**Objetivo:** ter uma camada única e testável para executar tarefas no agente local.

**Escopo:**
- Interface de adapter em `src/agents/` com as operações da seção 10.1:
  - executar uma tarefa headless com streaming;
  - perfis de permissão (somente leitura; leitura e comandos; edição liberada);
  - retomar sessão;
  - saída estruturada validada por JSON Schema.
- Implementação para o Claude Code, com `claude -p --output-format stream-json`, `--resume`, `--json-schema`, `--allowedTools`/`--disallowedTools` e `--permission-mode`. Confirme as flags com `claude --help` da versão instalada e registre a versão mínima suportada.
- Parser do `stream-json`: texto parcial, chamadas de ferramenta, resultado final, erros e o `session_id`.
- Model `AgentRun` com o registro de cada execução (propósito, comando, status, log, início e fim).
- Limite de execuções simultâneas configurável (padrão: 2).
- Página de diagnóstico simples: o `claude` está instalado? Qual versão? Uma execução de teste funciona?

**Fora do escopo:** qualquer tarefa de IA concreta (explicar, chat, lote...).

**Aceite:**
- [ ] Testes com `process::fake()` cobrem: montagem do comando por perfil de permissão, parsing do stream (incluindo saída parcial e erro), retomada de sessão e respeito ao limite de concorrência.
- [ ] O perfil de revisão nunca inclui ferramentas de edição (teste explícito).
- [ ] A página de diagnóstico mostra o resultado real na máquina do usuário.

### T11 — Explicações sob demanda e tempo real (SSE)

- **Branch:** `feat/explicacoes`
- **Especificação:** seções 5 (tempo real), 7 (passo 4), 10.2, 10.3 e 10.4
- **Skills:** `queues-and-workflows`, `inertia-frontend`, `testing-laravel-rust-apps`

**Escopo:**
- Infraestrutura de SSE reutilizável: endpoint de eventos por revisão e um composable no frontend. A T12 também vai usá-la.
- Tarefa "explicar passo": contexto da seção 10.3 (sem intenção e sem skills por enquanto; entram na T13 e na T14). A saída estruturada traz resumo, explicação por inserção e por deleção, e impactos.
- Explicação sob demanda (seção 10.4, decisões 51 a 53): o revisor pede a de cada passo pelo botão "Explicar" ou pela tecla `e`, com o modelo escolhido no select "Modelo da IA" da coluna. A ideia inicial, uma fila com prioridade que explicava todo o roteiro, foi trocada durante a tarefa por gastar tokens em passos triviais.
- Passos movidos e gerados não passam pela IA.
- Coluna direita: explicação renderizada, com estados gerando / pronta / falhou, botões "Explicar", "Explicar de novo" e "Tentar de novo", e o modelo que gerou a explicação.
- Substituir o polling da análise (T04) pelo SSE.

**Aceite:**
- [ ] Nenhum passo é explicado sem que o revisor peça; o botão "Explicar" e a tecla `e` pedem a explicação com o modelo escolhido.
- [ ] O status muda na tela sem recarregar a página.
- [ ] Testes com `process::fake()` cobrem o pedido, o modelo, o contexto enviado e a falha.

### T12 — Chat do passo e chat global

- **Branch:** `feat/chat`
- **Especificação:** seções 9 (coluna direita), 9.1 (`/` e `g`), 10.2 e 13 (`conversations`, `messages`)
- **Skills:** `database-and-models`, `inertia-frontend`, `testing-laravel-rust-apps`

**Escopo:**
- Models `Conversation` e `Message`. Uma conversa por passo e uma conversa global por revisão, cada uma com sua sessão do Claude Code, retomada a cada mensagem.
- Perfil de permissão: leitura e comandos (por exemplo, rodar testes), **nunca edição**.
- Resposta exibida aos poucos por SSE, mostrando os comandos executados pela IA (por exemplo, "rodou `cargo test`").
- Contexto inicial da conversa: o mesmo do passo (T11) ou o da revisão (global).
- Atalhos `/` e `g`.

**Aceite:**
- [ ] Perguntar algo num passo responde com o texto chegando aos poucos, e a conversa persiste ao recarregar.
- [ ] Uma tentativa de edição da IA no chat é bloqueada pelo perfil de permissão (teste).
- [ ] O chat global tem acesso ao contexto da revisão inteira.

### T13 — Sessão do agente: sugestão, intenção e aderência

- **Branch:** `feat/sessao-do-agente`
- **Especificação:** seções 3 (princípio 3), 7 (passo 1) e 10.5
- **Skills:** `database-and-models`, `inertia-frontend`, `testing-laravel-rust-apps`

**Escopo:**
- Leitura das sessões do Claude Code de um repositório (`~/.claude/projects/<caminho codificado>/*.jsonl`). Os registros têm `cwd`, `gitBranch`, `sessionId` e `timestamp`. Isole o formato no adapter, pois ele pode mudar entre versões.
- Sugestão da sessão pelos critérios da seção 10.5, com o motivo exibido. O revisor confirma, troca ou segue sem sessão. Tudo isso no formulário de nova revisão (T03).
- Importar a intenção: prompts do usuário e plano da sessão. Importar a lista de skills carregadas pelo agente.
- Área "Intenção" na revisão e tarefa de IA de aderência: o que foi pedido e não feito, e o que foi feito sem ser pedido.
- A explicação dos passos (T11) passa a receber a intenção como contexto.

**Aceite:**
- [ ] Ao criar uma revisão de uma branch feita pelo Claude Code, a sessão certa é sugerida com o motivo.
- [ ] A intenção importada aparece na revisão, e a análise de aderência é gerada.
- [ ] Testes com fixtures de `.jsonl` cobrem a sugestão, sessões de outro diretório e arquivo malformado.

### T14 — Convenções do projeto e aba de skills

- **Branch:** `feat/convencoes`
- **Especificação:** seções 3 (princípio 4), 9 (Skills), 10.2 e 13 (`convention_findings`)
- **Skills:** `database-and-models`, `inertia-frontend`, `testing-laravel-rust-apps`

**Escopo:**
- Ler o `AGENTS.md`, o `CLAUDE.md` e as skills do repositório revisado (`.agents/skills`, `.claude/skills` e `.claude/commands`, se houver), pelo `head_ref` da rodada.
- Tarefa de IA "checar convenções" por passo, em segundo plano, junto ou logo após a explicação. Gera `convention_findings` com a skill e a regra violada.
- Indicar se a skill violada foi carregada pelo agente na sessão (T13).
- Aba de skills somente leitura: lista, conteúdo renderizado e destaque das skills aplicáveis ao passo atual.
- Alertas de convenção na coluna direita do passo.

**Aceite:**
- [ ] Um passo que viola uma regra de uma skill do repositório revisado mostra o alerta com a skill e a regra.
- [ ] A aba de skills mostra as skills do repositório revisado, e não as deste projeto (a menos que seja ele o revisado).

---

## Fase 4 — Fechar o ciclo e completar a v1

### T15 — Fechamento da rodada e envio do lote

- **Branch:** `feat/envio-do-lote`
- **Especificação:** seções 7 (passos 6 e 7) e 11
- **Skills:** `queues-and-workflows`, `inertia-frontend`, `testing-laravel-rust-apps`

**Escopo:**
- Fechar a rodada: resumo (aprovados, pedidos, dúvidas, reversões). Dúvidas pendentes bloqueiam o fechamento, com aviso.
- Montar o lote a partir dos pedidos de alteração e de reversão, editável antes do envio. O texto do lote pede que o agente siga as convenções de commit do repositório e commite as correções.
- Enviar retomando a sessão original (`--resume`) com o perfil de **edição liberada**, que é o único uso desse perfil. Acompanhamento ao vivo por SSE.
- Sem sessão vinculada: oferecer copiar o lote como texto.
- Ao terminar: verificar alterações não commitadas, avisar e oferecer pedir ao agente que as commite.
- Pedidos passam para `sent`.

**Fora do escopo:** abrir a próxima rodada (T16).

**Aceite:**
- [ ] Fechar a rodada mostra o resumo e o lote editável.
- [ ] O envio retoma a sessão certa, com o perfil de edição (teste com `process::fake()`).
- [ ] Sobras não commitadas geram o aviso.

### T16 — Rodadas seguintes: delta e pedidos atendidos

- **Branch:** `feat/rodadas`
- **Especificação:** seções 7 (passo 8) e 11
- **Skills:** `database-and-models`, `testing-laravel-rust-apps`

**Escopo:**
- Abrir uma nova rodada quando o agente termina, ou manualmente: o diff vai do `head_ref` da rodada anterior ao novo commit da branch.
- Roteiro só com o que mudou, pelas mesmas regras de passo e ordenação.
- Tarefa de IA "avaliar pedidos": cada pedido da rodada anterior vira `addressed` ou `not_addressed`, com link para o passo correspondente.
- Navegação entre rodadas na revisão. Concluir a revisão quando não há pendências.

**Aceite:**
- [ ] Após o lote, a rodada 2 mostra só as mudanças novas.
- [ ] Cada pedido aparece como atendido ou não atendido.
- [ ] A revisão pode ser concluída e aparece como concluída na lista.

### T17 — Origem `.patch` (modo só patch)

- **Branch:** `feat/origem-patch`
- **Especificação:** seções 8.4 e 11 (revisões com origem `.patch`)
- **Skills:** `validation-and-input`, `testing-laravel-rust-apps`

**Escopo:**
- Upload ou colagem de um arquivo `.patch`/`.diff` na nova revisão, vinculado a um repositório (que fornece as skills e o `AGENTS.md`).
- Análise só pelo conteúdo do patch: cabeçalhos de hunk, linhas de contexto e parse parcial tolerante a erro. Arquivos novos são analisados completos.
- Selo "modo só patch"; recursos indisponíveis (referências restantes, quem chama fora do patch) aparecem desativados, com explicação.
- A IA recebe só o patch, com instrução de não presumir o que está fora dele.
- Nova rodada a partir de um novo patch, com o delta calculado símbolo a símbolo.

**Aceite:**
- [ ] Um patch gerado com `git format-patch` vira uma revisão com passos por símbolo.
- [ ] O selo e os recursos desativados aparecem.
- [ ] Um segundo patch gera uma rodada só com os símbolos que mudaram.

### T18 — Mudanças grandes: estimativa e divisão em partes

- **Branch:** `feat/mudancas-grandes`
- **Especificação:** seção 12 e 13 (`round_parts`, `estimated_minutes`)
- **Skills:** `database-and-models`, `inertia-frontend`, `testing-laravel-rust-apps`

**Escopo:**
- Estimativa de tempo da rodada: valor fixo por passo ponderado pelas linhas alteradas, passando a usar a média real do revisor (`time_spent_seconds`, por linguagem e tipo de passo) quando houver histórico.
- Limites configuráveis por repositório (padrão: 40 passos revisáveis ou 60 minutos), na edição do repositório (T02).
- Proposta de divisão em partes: componentes independentes do grafo, cortados em camadas da ordem topológica quando passam do limite. Títulos gerados pela IA.
- O revisor aceita ou recusa a divisão; o roteiro passa a mostrar as partes.
- Observação de "mudança grande demais" no resumo da rodada (T15).

**Aceite:**
- [ ] Uma rodada acima do limite mostra a proposta de divisão, com partes coerentes com o grafo.
- [ ] A estimativa muda conforme o histórico de tempo do revisor.

### T19 — Histórico por repositório e acabamento da v1

- **Branch:** `feat/historico`
- **Especificação:** seções 9 (Histórico) e 14 (v1)
- **Skills:** `inertia-frontend`, `testing-laravel-rust-apps`

**Escopo:**
- Página de histórico por repositório: revisões, rodadas, decisões, pedidos e conversas, com busca por texto.
- Retomar uma revisão aberta exatamente no passo em que parou.
- Revisar a lista da v1 (seção 14) item a item e registrar nas notas de entrega o que ficou pendente, sem implementar nada fora desta tarefa.
- Atualizar o `README.md` com o uso do painel.

**Aceite:**
- [ ] O histórico mostra revisões antigas completas, e a busca encontra pedidos e mensagens.
- [ ] As notas de entrega trazem o checklist da v1 com o status de cada item.

---

## Depois da v1

Os itens da v2 (seção 14 da especificação) entram num novo roteiro, quando a v1 estiver concluída:
- pull requests do GitHub como origem;
- comando no terminal;
- aprendizado com correções repetidas;
- adapters de Codex e Gemini CLI.
