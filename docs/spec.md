# review-workspace — Especificação

> Nome provisório. Documento vivo: registra o escopo e as decisões do brainstorm iniciado em 2026-12-18. A v1 está implementada; o que falta é o da v2 (seção 14).

## 1. Problema

Com o desenvolvimento guiado por agentes de IA, o gargalo deixou de ser escrever código e passou a ser **revisá-lo**: muito código, em pouco tempo, que precisa ser entendido antes de ser aceito. Revisar um diff de cima para baixo, arquivo por arquivo (como na interface de pull requests do GitHub), obriga o revisor a reconstruir sozinho a ordem lógica da mudança, o motivo de cada parte e o que ela afeta.

## 2. Proposta

Um painel web local que transforma uma mudança feita por um agente em um **roteiro de revisão guiado**:

- cada alteração vira um passo, em **ordem de dependência** (se `B` usa `A`, revisa-se `A` antes);
- quando o revisor pede, a IA **explica** o passo: o que cada inserção e cada deleção faz e por quê, e que convenções do projeto ele descumpre;
- o revisor decide passo a passo e pode **conversar com a IA** sobre um trecho específico ou sobre a revisão inteira;
- ao final, os pedidos de correção voltam **em lote para o mesmo agente** que escreveu o código, e a rodada seguinte mostra só o que mudou.

A IA usada é a **IA local do usuário** (Claude Code, depois Codex e Gemini CLI), executada como processo na máquina. Não há integração com APIs de IA de terceiros.

## 3. Princípios

1. **A ordem é determinística; a narrativa é da IA.** O roteiro é ordenado por análise estática (tree-sitter), não pelo "palpite" da IA. A IA explica, não decide a sequência.
2. **A IA nunca edita durante a revisão.** Durante a revisão ela lê arquivos e executa comandos (como testes), mas não altera nada. Toda mudança passa pelo lote final. O código não muda debaixo dos pés do revisor.
3. **A intenção original faz parte da revisão.** O prompt e o plano que originaram a mudança são importados da sessão do agente, para verificar se o que foi feito corresponde ao que foi pedido.
4. **As convenções do projeto revisado são lei.** A IA sempre lê o `AGENTS.md`/`CLAUDE.md` e as skills do repositório revisado e aponta violações.
5. **Local e de usuário único.** Tudo roda na máquina do usuário; nada é publicado em serviços externos (o GitHub é só leitura).

## 4. Fora de escopo (por enquanto)

- Pontuação de risco por mudança.
- Múltiplos usuários, times, permissões.
- App mobile e API pública versionada.
- Escrever no GitHub (comentários, aprovação de PR).
- Revisão em tempo real enquanto o agente trabalha (a revisão começa quando ele termina).

## 5. Stack

- **Backend:** Laravel for Rust (beta 0.x; Axum + Tokio), no mesmo molde do projeto Notei.
- **Frontend:** Inertia + React 19 + TypeScript + Tailwind (Vite Plus), com os componentes visuais da biblioteca Liquid Glass (seção 15, decisão 28).
- **Banco:** SQLite (usuário único, local).
- **Tempo real:** Server-Sent Events (event streams de resposta do framework) para o texto da IA chegar aos poucos na tela e para o status das explicações e da análise. Como esse trabalho roda no worker da fila, outro processo, o stream de uma revisão lê o banco a cada segundo e envia o que mudou (decisão 54). Enquanto a IA responde num chat, ele lê quatro vezes por segundo, para o texto aparecer aos poucos (decisão 60). O fluxo é só do servidor para o navegador; o que o revisor envia (mensagens, decisões) vai por requisições HTTP comuns. Dispensa rodar um servidor de WebSockets à parte.
- **Processos:** módulo `process` do framework (`start()`, `chunks()`, `stop()`) para executar o Claude Code e os testes.
- **Trabalho em segundo plano:** filas e workflows do framework.
- **Sistemas:** Windows, macOS e Linux, com um aplicativo desktop e um pacote que abre no navegador para cada um em cada release (decisões 99, 100 e 102 a 105).
- **Análise de código:** `gix` (git) e `tree-sitter` com as gramáticas de Rust, PHP, TypeScript e Vue.

### Skills reaproveitadas do Notei

`writing-laravel-rust-apps`, `database-and-models`, `queues-and-workflows`, `validation-and-input`, `testing-laravel-rust-apps`, `inertia-frontend`, `commit-conventions`, `upgrading-laravel-rust`.

Não se aplicam: `notei-architecture` (app Flutter e API versionada) e `notei-overview`, que será substituída por uma `review-workspace-overview`. `auth-and-authorization` fica opcional (usuário único).

## 6. Glossário

- **Repositório:** um repositório git local cadastrado no painel.
- **Origem:** de onde vem a mudança: branch contra branch, arquivo `.patch` ou (v2) pull request do GitHub.
- **Revisão:** o processo completo de revisar uma mudança; tem uma ou mais rodadas.
- **Rodada:** uma passada de revisão sobre um diff. A rodada 1 cobre a mudança inteira; as seguintes, só o que mudou desde a anterior.
- **Parte:** subdivisão opcional de uma rodada grande, formada por grupos independentes do grafo de dependências.
- **Passo:** uma unidade do roteiro; em geral um **símbolo** alterado (função, método, struct, classe, componente).
- **Decisão:** o que o revisor fez em um passo: aprovar, pedir alteração, marcar dúvida/adiar, pedir reversão.
- **Lote:** o conjunto de pedidos de alteração e reversão enviado ao agente ao fim de uma rodada.
- **Sessão do agente:** a sessão do Claude Code que gerou a mudança (arquivo `.jsonl` em `~/.claude/projects/`).

## 7. Fluxo principal

1. **Início.** O revisor escolhe um repositório e uma origem no painel. O painel **sugere** a sessão do agente que gerou a mudança (ver 10.5); o revisor confirma, troca ou segue sem sessão.
2. **Snapshot.** O painel grava os commits (ou o conteúdo do `.patch`) da origem, para que a revisão continue consistente mesmo se o repositório mudar depois. **Só o que está commitado entra na revisão.** Se houver alterações não commitadas no repositório, o painel avisa: "N arquivos com alterações não commitadas não fazem parte desta revisão".
3. **Análise estática** (rápida, síncrona ou em job curto):
   1. calcular o diff;
   2. analisar a versão antiga e a nova de cada arquivo alterado com tree-sitter;
   3. associar cada bloco alterado (hunk) ao símbolo que o contém;
   4. detectar símbolos movidos ou renomeados sem alteração;
   5. montar o grafo de dependências entre os símbolos alterados;
   6. ordenar topologicamente, agrupar ciclos e encaixar testes;
   7. criar os passos.
4. **Roteiro disponível.** O revisor já pode começar. Se a mudança for grande, o painel propõe dividi-la em partes (ver seção 12). A IA já começa sozinha a comparar a mudança com o pedido, se houver uma sessão do agente (decisão 66). As explicações, com a checagem de convenções, não: o revisor pede a de cada passo que quiser (seção 10.4).
5. **Revisão.** Passo a passo, com atalhos de teclado, chat por passo e chat global.
6. **Fechamento da rodada.** O painel gera um resumo (aprovados, pedidos, dúvidas, reversões) e monta o lote.
7. **Envio do lote.** O revisor confirma e o painel retoma a sessão original do agente com o lote. Quando o agente termina com tudo commitado, o painel abre uma nova rodada; fora isso, o revisor a abre quando a branch tiver commits novos.
8. **Nova rodada.** Mostra só o que mudou desde a anterior e o status de cada pedido (atendido ou não atendido, com a alteração correspondente).
9. **Conclusão.** Fechar uma rodada sem nenhum pedido, novo ou antigo, conclui a revisão, que fica no histórico. Commits novos na branch permitem abrir outra rodada, e a revisão volta para Abertas.

## 8. Roteiro de revisão

### 8.1 Tipos de passo

| Tipo | Quando | Apresentação |
| --- | --- | --- |
| Símbolo | Função, método, struct, enum, trait, classe, interface, tipo, teste, e as partes de um componente Vue (template, props, emits, `computed`, `watch`, composables) alterado, criado ou removido | Diff do símbolo, explicação, quem chama e quem é chamado |
| Bloco (hunk) | Alteração fora de qualquer símbolo: migrations, configuração, CSS, documentação, imports | Diff do bloco e explicação |
| Grupo cíclico | Símbolos que dependem uns dos outros (A usa B e B usa A) | Um único passo, com nota sobre o ciclo |
| Movido/renomeado | Símbolo que mudou de lugar ou de nome sem mudar o corpo | Recolhido, em uma linha ("movido de X para Y, sem alteração") |
| Gerado | Lockfiles, builds, arquivos gerados | Recolhido, com resumo de uma linha, sem explicação da IA |

Como a análise monta os passos de um arquivo (decisões 18 a 21):

- **Dono de cada linha.** Cada linha do diff pertence ao símbolo mais interno que a contém: linhas adicionadas e de contexto, pela versão nova do arquivo; linhas removidas, pela antiga. O passo de um símbolo traz só as linhas dele, com os atributos e comentários de documentação escritos logo acima.
- **`impl`, `trait` e `mod`.** Quando são novos ou removidos por inteiro, são só o invólucro dos seus itens: os métodos e funções têm passos próprios e o contêiner não ganha um (o nome do método já traz o tipo, como `Cart::total`). O contêiner tem passo quando muda algo que ele declara fora dos itens com passo (cabeçalho, constantes, `use`), ou quando não tem nenhum item com passo.
- **Classes (PHP e TypeScript).** Classe, interface, trait e enum declaram um tipo, e o cabeçalho diz o que ele estende e implementa. Por isso, criados ou removidos, sempre têm passo próprio (cabeçalho, propriedades, constantes, `use` de traits, métodos abstratos), que vem antes dos métodos. Alterados, seguem a regra do `impl`: só ganham passo quando muda algo fora dos métodos (decisão 40).
- **Símbolos de PHP:** funções, classes, interfaces, traits, enums e métodos com corpo. Os testes do Pest (`test()`, `it()`) e os blocos `describe()` também são símbolos, nos arquivos de teste.
- **Símbolos de TypeScript e JavaScript:** funções, classes, métodos (inclusive campos de classe com arrow function), interfaces, `type`, enums e `const`/`let` no topo do arquivo cujo valor é uma função, exportados ou não (decisão 41). Nos arquivos de teste, `describe()`, `it()` e `test()` (com variantes como `it.each(...)` e `test.skip`) são símbolos. Arquivos `.js`, `.jsx`, `.mjs` e `.cjs` são lidos pela mesma análise.
- **Testes como chamada** (Jest, Vitest, Pest): cada `it()`/`test()` é um passo, com a descrição como nome, precedida pelas dos `describe` em que está (`cart › adiciona um item`). O `describe` é só o invólucro, como o `mod tests` do Rust: ganha passo próprio quando muda o seu próprio código, como um `beforeEach` (decisão 39).
- **Linhas em branco** entre símbolos não geram bloco. Um arquivo cujas únicas mudanças sejam linhas em branco ainda aparece no roteiro, como bloco.
- **Gerados:** lockfiles conhecidos, `public/build/` e os arquivos com `linguist-generated` no `.gitattributes` do commit revisado (na raiz e nas pastas). Um `-linguist-generated` explícito tira o arquivo da lista.
- **Movidos e renomeados** (decisões 46 a 48). O diff mostra um símbolo que mudou de lugar como uma remoção e uma criação. Os dois viram um passo só quando são da mesma linguagem e do mesmo tipo de símbolo e nenhum outro par serve:
  - **Sem alteração:** o código é o mesmo, ignorando a indentação, os espaços, as linhas em branco e o próprio nome. O passo é do tipo movido, recolhido em uma linha ("movido de `src/cart.rs` para `src/money.rs`, sem alteração"), com o diff a um clique. É `renamed` quando o nome mudou e `moved` quando só o lugar mudou (outro arquivo, ou outro tipo, como `Cart::total` → `Order::total`). Um símbolo que só trocou de posição no mesmo arquivo, com o código idêntico linha a linha, também é movido.
  - **Com alteração:** os dois têm o mesmo nome, nenhum outro símbolo removido ou criado tem esse nome, e pelo menos metade das linhas se mantém. O passo é um símbolo comum (`modified`), no lugar novo, com uma nota de onde estava e o diff da versão antiga para a nova do símbolo. Renomear e alterar ao mesmo tempo não é reconhecido: fica como remoção e criação.

### 8.2 Ordenação

- Ordem topológica do grafo de dependências: o que é usado vem antes de quem usa.
- Componentes fortemente conexos (ciclos) viram um grupo cíclico.
- **Testes aparecem logo depois do símbolo que testam.** Um teste que cobre vários símbolos aparece depois do último deles.
- Empate na ordem: arquivo e posição no arquivo.

Como a ordenação monta o roteiro (decisões 34 a 37):

- **Dependências.** Um símbolo depende de outro símbolo alterado quando o seu código chama, nomeia ou usa o outro: chamadas (`helper()`, `Cart::new()`, `self.total()`), tipos (em assinaturas, `impl` e literais) e caminhos (`Shape::Circle` depende de `Shape`), inclusive dentro de macros como `assert_eq!`. Os métodos de um `impl` dependem também do tipo e da trait que o `impl` nomeia. Variáveis locais não contam, e um método chamado num valor de tipo desconhecido (`compra.delete()`) só conta quando o tipo do método é nomeado no mesmo código (`compra: &Compra`) e não há outro tipo nomeado com método de mesmo nome. Um caminho cujo módulo não bate (`models::Policy::delete`, com o tipo reexportado pelo módulo pai) ainda é ligado pelo tipo e pelo membro. A resolução usa os `use` do arquivo, o caminho do módulo e o arquivo do símbolo; nome ambíguo não gera dependência. Um nome importado explicitamente é o item importado: se o caminho do import não leva a um símbolo alterado, só vale um item reexportado por um módulo acima dele (o `index.ts` de uma pasta, o `mod.rs`); senão o nome é de outro código (um pacote, ou um item sem alteração) e não gera dependência. Um import pode renomear o item (`use Cart as Basket`). Símbolos só dependem de símbolos da mesma família de linguagens (TypeScript e JavaScript são uma só).
- **PHP.** O módulo de um arquivo é o seu `namespace`, e um nome sem `use` vale primeiro para o mesmo namespace. `$this->metodo()` liga aos métodos da classe e dos traits que ela usa, `self::` e `static::` à própria classe e `parent::` à classe que ela estende. `new Cart`, tipos de parâmetro e retorno, `extends`, `implements`, `instanceof`, atributos e `Cart::CONSTANTE` contam como uso da classe.
- **TypeScript e JavaScript.** O módulo de um arquivo é o seu caminho sem a extensão (`index` vale pela pasta). Imports relativos são resolvidos a partir do arquivo; aliases como `@/` e pacotes valem pelo fim do caminho. Contam as chamadas, `new`, os tipos (inclusive os argumentos de tipo de uma chamada, como `defineProps<Props>()`), os componentes renderizados em JSX (`<Pill />`), `extends` e os acessos a classes e imports (`Color.Red`, `api.load()`); `this.metodo()` liga aos métodos da própria classe e `super.metodo()` aos da classe estendida.
- **Vue.** Um componente é da família do TypeScript: o script importa arquivos `.ts` e `.js`, e eles importam componentes. O módulo de um `.vue` é o seu caminho sem a extensão, e o import padrão de um `.vue` é sempre o componente, com qualquer nome local. O template e os valores reativos seguem a seção 8.3.
- **Passos sem símbolo** (blocos e gerados) ficam no lugar que a ordem de arquivo lhes dá; só os símbolos se movem.
- **Grupo cíclico.** Os símbolos que se usam em ciclo viram um único passo, com o nome dos membros (`is_even, is_odd`), o arquivo do primeiro e o diff dos membros agrupado por arquivo, cada um sob uma linha `diff --git a/x b/x`. Recursão de um símbolo em si mesmo não é ciclo. Quem usa um membro depende do grupo inteiro.
- **Testes.** São testes as funções com atributo `test` (`#[test]`, `#[tokio::test]`, `#[laravel::test]`...), tudo o que está num módulo `#[cfg(test)]` ou `tests`, e todo símbolo de arquivos em `tests/`. Um teste entra logo depois do último passo que ele usa, direta ou por funções auxiliares de teste, e `tests_step_id` guarda esse passo. Uma auxiliar sem alvo próprio acompanha o primeiro teste que a usa, e vem antes dele. Teste sem alvo vai para o fim, na ordem de arquivo. O código de produção nunca depende de testes. Em PHP, são testes os arquivos em `tests/` ou terminados em `Test.php` (métodos do PHPUnit e chamadas do Pest); em TypeScript e JavaScript, os arquivos `*.test.*`, `*.spec.*` e os de pastas `__tests__/`.

### 8.3 Componentes Vue

A análise de arquivos `.vue` cobre o `<script>` e o `<template>` (decisões 42 a 45):

- **Símbolos do `<script>`** (inclusive o `<script setup>`, lido como TypeScript ou JavaScript conforme o `lang`): funções, `computed`, `watch`/`watchEffect`, `defineProps` (também dentro de `withDefaults`), `defineEmits` e chamadas de composable no topo do script (`const cart = useCart()`, `const { items, add } = useCart()`, `useHead(...)`). Cada um é um passo, como em TypeScript. `ref`, `reactive` e as outras `const` são estado, não símbolo: suas linhas viram bloco.
- **Nomes no roteiro:** o template é `CartItem <template>`, as props são `CartItem.props` e os emits `CartItem.emits` (o componente é o nome do arquivo, ou da pasta num `index.vue`); um `watch` leva o que observa (`watch(items)`), e `computed` e composables levam o nome da variável (`total`, `{ items, add }`). As etiquetas são Template, Props, Emits, Computed, Watch e Composable.
- **`<template>`:** o template de um componente alterado vira um passo próprio. Ele depende:
  - dos símbolos do `<script>` que usa nas expressões (`{{ }}`, `v-if`, `:prop`, `@evento`, `v-for`): funções, `computed`, o que os composables devolvem, as props (pelo nome ou por `props.x`) e os emits (`$emit`);
  - dos componentes filhos que renderiza (`<CartItem>` ou `<cart-item>`), resolvidos pelos imports do `<script>`: do que mudou entre as props, os emits e o template de cada filho.
- **Valores reativos:** dentro do script, quem lê um `computed`, as props, o `emit` ou o que um composable devolveu depende do passo que os declara (`total.value`, `props.item`, `emit('remove')`).
- **Props e emits como contrato:** se um componente filho muda suas props ou emits, os templates que o usam aparecem depois dele no roteiro, e a explicação aponta se o uso continua compatível.
- `<style>` alterado vira um passo do tipo bloco, assim como as linhas das tags `<script>` e os imports.
- **Options API** (`export default { props, computed, methods }` ou `defineComponent`): fora da v1. O objeto vira bloco; o `<template>` continua sendo um passo e depende dos filhos importados.

### 8.4 Origem `.patch` (modo só patch)

Com origem `.patch`, a análise usa **apenas o conteúdo do patch**, sem consultar o código do repositório. Consequências:

- Os símbolos são identificados a partir das linhas de contexto, do cabeçalho do hunk (`@@ ... @@ fn nome`) e de um parse parcial com tolerância a erro. Arquivos novos vêm completos no patch e são analisados normalmente.
- O grafo de dependências considera só os símbolos presentes no patch. "Quem chama" e "quem é chamado" mostram apenas o que aparece no patch, com um aviso de que quem chama de fora dele não aparece.
- Um método que o patch não nomeia (o cabeçalho de hunk padrão do git só mostra `impl Cart {`) vira um passo do seu tipo, `impl Cart`: o painel não adivinha qual método é.
- A busca por referências restantes a símbolos removidos (8.6) não está disponível: o passo mostra isso no lugar do resultado.
- A IA recebe só o patch como código e é instruída a não presumir o que está fora dele.
- O painel mostra um selo "modo só patch" na revisão, para deixar claro o que a análise não cobre.

As skills e o `AGENTS.md` continuam vindo do repositório ao qual a revisão pertence. Eles são o contexto de convenções, não o código analisado. São lidos do último commit da branch padrão, seja qual for a branch em checkout (decisão 91).

Como a revisão é aberta (decisões 88 a 90):

- O patch entra por arquivo (escolhido ou solto no campo) ou colado, com até 10 MB. Servem as saídas do `git format-patch`, do `git diff` e do `diff -u`.
- O nome da revisão vem preenchido com o assunto do commit ou o nome do arquivo, e o revisor pode trocá-lo.
- A sessão do agente é sugerida pelos arquivos e pela data do patch (seção 10.5).
- Um patch idêntico ao de uma rodada de outra revisão do repositório é recusado.

### 8.5 Limitações conhecidas da análise

O tree-sitter faz análise sintática, não semântica: a resolução de "quem chama quem" é heurística (nome, imports, `use`, namespaces). Pode haver falsos positivos (nomes iguais) e falsos negativos (chamadas dinâmicas, macros, `$this->$method()`, injeção de dependência). Se isso se mostrar insuficiente, a evolução natural é consultar language servers (rust-analyzer, intelephense, tsserver, vue-language-server).

### 8.6 Deleções

Além da explicação de por que o código foi removido, o painel procura no repositório referências que ainda apontem para o símbolo removido e avisa caso encontre.

A busca lê todo o código do `head_ref` (nas linguagens analisadas, sem os arquivos gerados) e usa a mesma resolução heurística da ordenação (seção 8.2). Cada local é o símbolo que ainda usa o removido, com o arquivo e a linha em que esse símbolo começa, e leva ao passo dele quando ele também mudou. Código fora de qualquer símbolo, como um `use` ou `import` que sobrou, não entra na busca (decisão 49).

## 9. A tela de revisão

Três colunas, redimensionáveis pelas linhas entre elas (decisão 61):

- **Esquerda: roteiro.** A lista de passos em ordem, com o estado de cada um (pendente, aprovado, alteração pedida, dúvida, reversão pedida) e da sua explicação, quando foi pedida (gerando, pronta, falhou). Mostra o progresso da rodada.
- **Centro: código.** O arquivo completo, na versão nova, com as linhas do passo destacadas como num diff (adicionadas e removidas, com a numeração das duas versões) e o resto como contexto, numa caixa com rolagem própria que abre na primeira mudança do passo (decisão 55). Mudanças de outros passos no mesmo arquivo aparecem como o código está agora, sem destaque. Passos movidos e gerados, e arquivos que não dá para ler no commit, mostram só o diff. Tudo com realce de sintaxe e acesso rápido a quem chama e a quem é chamado, inclusive símbolos que não foram alterados. "Quem chama" e "Quem é chamado" são cápsulas ao lado do "depende de", cada uma com a contagem, que abrem um menu com o nome, o arquivo e a linha de cada símbolo; os que mudaram na rodada levam ao passo deles, e os outros aparecem esmaecidos, só como referência (decisão 50).
- **Direita: IA.** As convenções que o passo descumpre, cada uma com a skill, a regra e se o agente carregou a skill na sessão; a explicação do passo, pedida pelo botão "Explicar" ou pela tecla `e` (seção 10.4); e o chat do passo. O modelo escolhido na caixa de pergunta vale para as explicações e para os chats. A caixa de pergunta fica fixa na base da coluna, como nas extensões de IA das IDEs: o campo, que cresce com o texto, e, no rodapé dele, o assunto (Passo ou Revisão, que alterna entre o chat do passo e o chat global), o modelo e o botão de enviar (seção 10.6, decisão 69).

Outras áreas do painel:

- **Repositórios:** a página inicial, `/`, com o cadastro e os repositórios locais, os de atividade mais recente primeiro. Cada um mostra a branch em uso na pasta, a última atividade, as revisões abertas e concluídas, os passos decididos e o tempo que falta nas rodadas em revisão, e as revisões em análise, prontas para fechar, com lote enviado ou com falha. O cabeçalho soma as revisões abertas, os passos por decidir e o tempo de todos. Uma pasta que não dá para ler aparece com um aviso (decisões 107 e 108). A edição traz também os limites de uma rodada, em passos e em minutos (seção 12.2). Ao sair do campo de caminho, o cadastro lê a pasta e sugere o nome e a branch padrão (decisões 10 a 12). Um botão ao lado do campo abre o explorador de arquivos do sistema para escolher a pasta (decisão 38).
- **Nova revisão:** escolha da origem, vínculo com a sessão do agente e modelo da IA que compara a mudança com o pedido, num diálogo sobre a página atual (decisão 64).
- **Excluir revisão:** pela página do repositório ou pela página da revisão, com confirmação (decisão 70).
- **Skills:** um diálogo, aberto pelo botão "Skills" da tela do passo e da página da revisão, ou por uma skill citada num alerta (decisão 73). Mostra, somente para leitura, o `AGENTS.md`, o `CLAUDE.md`, as skills (`.agents/skills`, `.claude/skills`) e os comandos (`.claude/commands`) do repositório revisado, como estão no commit da revisão. As que valem para o passo atual vêm primeiro, com destaque, e cada uma indica se o agente a carregou na sessão.
- **Página da revisão:** à esquerda, os arquivos alterados e o roteiro; à direita, o aviso de alterações não commitadas, a intenção (pedidos, plano e skills da sessão) e a aderência. A partir da rodada 2, a avaliação dos pedidos anteriores vem no lugar da aderência (decisão 85). Numa janela estreita, tudo vira uma coluna, com a intenção antes do roteiro (decisão 75).
- **Mudança grande:** no topo do roteiro, o número de passos e a estimativa de tempo da rodada, com o que falta depois da primeira decisão. Acima do limite, vem a proposta de divisão, com os passos, os minutos e os arquivos principais de cada parte. Com a divisão aceita, cada parte abre com o título, quantos passos já foram decididos e a estimativa, tanto na página da revisão quanto no roteiro da tela do passo (seção 12.2).
- **Rodadas:** com mais de uma, o cabeçalho da página da revisão, do passo e do fechamento tem um menu para ir a qualquer rodada. As anteriores ficam só para leitura.
- **Pedidos das rodadas anteriores:** na página da revisão e no fechamento, cada pedido com o status, o que foi pedido, a opinião da IA e links para os passos que o atendem. O revisor pode corrigir o status, dispensar o pedido ou refazer a avaliação com outro modelo (decisões 82 e 86).
- **Intenção:** na página da revisão, os pedidos, o plano e as skills importados da sessão do agente, com os pedidos e o plano recolhidos até o revisor abrir, e a análise de aderência (o que foi pedido e não feito, o que foi feito sem ser pedido), feita assim que o roteiro fica pronto e refeita quando o revisor pede, com atalhos para os passos citados. A aderência aparece só na rodada 1.
- **Fechamento da rodada:** uma página própria, aberta por "Fechar a rodada" quando não há mais passos pendentes (decisão 77). Mostra o resumo das decisões, os passos que ainda impedem o fechamento, o lote editável, a sessão e a pasta em que o agente vai trabalhar e, depois do envio, o que ele faz, ao vivo.
- **Revisões e histórico:** a página de cada repositório, `/repositories/{repositório}`, aberta pela página inicial ou pelo nome do repositório na página da revisão (decisões 96 e 107). Traz todas as revisões dele, primeiro as abertas, com o progresso da rodada mais recente, e depois as concluídas, das mais recentes para as mais antigas. Cada uma leva à página da revisão e mostra um resumo, que se abre ali mesmo com as rodadas, quantos passos receberam cada decisão, os pedidos com o que foi feito deles e as conversas, com links para a rodada e para os passos. A busca filtra as revisões e mostra os trechos encontrados, cada um com um link para o passo ou a conversa (decisão 97).
- **Aparência:** tema (sistema, claro ou escuro), fonte da interface (Inter, Geist ou a do sistema), fonte do código (JetBrains Mono, Fira Code ou a do sistema), tamanho do código (12 a 16 px) e ligaduras no código. As preferências ficam salvas no navegador.

### 9.1 Atalhos de teclado (v1)

| Tecla | Ação |
| --- | --- |
| `j` / `k` | Próximo / passo anterior |
| `a` | Aprovar |
| `c` | Pedir alteração (abre campo de texto) |
| `d` | Marcar dúvida/adiar |
| `r` | Pedir reversão |
| `e` | Pedir à IA a explicação do passo (num passo que já tem explicação, gerar outra é pelo botão "Explicar de novo") |
| `/` | Escrever no chat do passo (`Enter` envia, `Shift+Enter` quebra a linha, `Esc` sai do campo); na página de um repositório, buscar nas revisões |
| `g` | Alternar para o chat global, já com o campo em foco; no chat global, voltar ao do passo |
| `u` | Ir para o próximo passo pendente |
| `n` / `p` | Próxima / mudança anterior do passo (cada trecho seguido de linhas adicionadas ou removidas) |
| `f` | Ver o código em tela cheia (`f` ou `Esc` saem) |
| `?` | Mostrar todos os atalhos |
| `Ctrl+K` (`⌘K` no Mac) | Ir para uma página: lista as páginas do painel, com busca, no estilo das IDEs |
| `Ctrl+B` (`⌘B` no Mac) | Abrir ou fechar a barra lateral |

## 10. Integração com a IA

### 10.1 Adapter de agente

Uma interface de adapter isola tudo que é específico de cada agente. A v1 implementa só o **Claude Code**; Codex e Gemini CLI entram na v2 como novos adapters.

Responsabilidades do adapter:

- **Executar uma tarefa sem interação** (modo headless `claude -p`, com saída estruturada em streaming) e devolver o texto e os eventos de ferramenta em pedaços.
- **Restringir permissões por tarefa:** durante a revisão, só leitura e execução de comandos (sem ferramentas de edição). No envio do lote, edição liberada, com um limite de tempo próprio (padrão: 60 minutos, `AGENT_BATCH_TIMEOUT`).
- **Retomar uma sessão** (`--resume <id>`) para o envio do lote.
- **Localizar e ler sessões** do agente para um repositório, para importar intenção, plano e skills carregadas.

> Confirmado na versão 2.1.353 do Claude Code (versão mínima suportada: **2.1.337**, a partir da qual as listas de ferramentas em um único valor separado por vírgulas funcionam sem erro). Cada tarefa roda `claude -p --output-format stream-json --verbose --include-partial-messages`, com o prompt pela entrada padrão. Os perfis de permissão são: **somente leitura** (`--permission-mode dontAsk`, `--tools Read,Grep,Glob`, `--disallowedTools Bash,Edit,Write,NotebookEdit`); **leitura e comandos** (`dontAsk`, `--tools Read,Grep,Glob,Bash`, `--allowedTools Bash`, `--disallowedTools Edit,Write,NotebookEdit`); **edição liberada** (`--permission-mode acceptEdits`, `--tools default`, `--allowedTools Bash`). A retomada usa `--resume <id>` e a saída estruturada usa `--json-schema`, que o Claude Code valida e devolve em `structured_output`. O modelo vai em `--model`, por um dos apelidos que o adapter oferece (Sonnet, o padrão, Haiku, Opus e Fable), que apontam sempre para a versão mais recente de cada modelo. O limite de execuções simultâneas (padrão: 2, `AGENT_MAX_CONCURRENT_RUNS`) vale para o servidor e o worker da fila juntos. A página **Diagnóstico** mostra se o `claude` está instalado, a versão e o resultado de uma execução de teste. O formato do `.jsonl` das sessões (10.5) fica para a tarefa que o usa.
>
> O perfil **leitura e comandos** nega as ferramentas de edição, mas roda qualquer comando de shell, e um comando ainda pode escrever arquivos (`sed -i`, `git checkout`). Isso é uma escolha (decisão 57): o prompt proíbe alterações, e a barreira do perfil vale para as ferramentas de edição.

### 10.2 Tarefas de IA

| Tarefa | Sessão | Permissões | Quando |
| --- | --- | --- | --- |
| Explicar passo e checar convenções | Nova, própria do painel | Só leitura e comandos | Sob demanda: botão "Explicar" ou tecla `e`, com o modelo escolhido (decisões 51 e 71) |
| Analisar aderência à intenção | Nova, própria do painel | Só leitura | Segundo plano, assim que o roteiro da rodada 1 fica pronto, se a revisão tem sessão do agente; ou de novo, quando o revisor pede (decisão 66) |
| Chat do passo | Uma sessão por conversa, retomada a cada mensagem | Só leitura e comandos (ex.: rodar testes) | Sob demanda |
| Chat global | Idem | Idem | Sob demanda |
| Avaliar pedidos atendidos | Nova, própria do painel | Só leitura | Segundo plano, assim que o roteiro de uma nova rodada fica pronto, se há pedidos a conferir; ou de novo, quando o revisor pede (decisão 86) |
| Dar títulos às partes | Nova, própria do painel | Só leitura | Assim que o revisor aceita a divisão; ou de novo, se falhar (decisão 94) |
| Aplicar lote | **Sessão original do agente** (`--resume`) | Edição liberada | Ao confirmar o envio |

As tarefas do painel nunca usam a sessão original do agente, para não poluir o contexto dela. Só o lote vai para essa sessão.

### 10.3 Contexto enviado para explicar um passo

- Diff do passo, com cada trecho de linhas adicionadas ou removidas identificado (I1, D1...), e o código em volta de cada parte alterada (15 linhas acima e abaixo, numeradas), da versão nova do arquivo. O arquivo inteiro não vai: se precisar de mais, a IA lê o arquivo no commit revisado com `git show` (decisão 53).
- O resumo das explicações já geradas dos passos de que ele depende.
- Intenção (pedidos e plano) da sessão do agente, se houver, cortada em 6.000 caracteres no total.
- No modo só patch, o código em volta é só o que o patch mostra, e a IA é instruída a não presumir o resto nem procurá-lo no repositório.
- As convenções do repositório, lidas no commit revisado: o texto do `AGENTS.md` e do `CLAUDE.md` (até 20.000 caracteres cada) e, das skills e dos comandos, só o nome e a descrição. A IA lê com `git show` as skills que valem para o passo (decisão 72).
- Saída pedida em formato estruturado: resumo, explicação por inserção e por deleção, impactos, alertas de convenção. O tamanho da resposta é proporcional ao da mudança: um import ou uma linha de configuração pede uma frase, não uma análise. O prompt diz quantas linhas o passo alterou e quanto escrever, e o schema da saída limita o tamanho de cada texto e o número de impactos: até 5 linhas, 200 caracteres e 1 impacto; até 40, 400 e 2; acima disso, 700 e 4 (decisão 53).

### 10.4 Explicações sob demanda

- Nenhum passo é explicado sem que o revisor peça: pelo botão "Explicar" na coluna da IA ou pela tecla `e`. Na tela do passo, quem decide o que a IA analisa é o revisor (decisão 51).
- A mesma execução compara o passo com as convenções do repositório e devolve as regras que ele descumpre (decisão 71). Gerar a explicação de novo refaz a checagem.
- O modelo é escolhido no rodapé da caixa de pergunta (decisão 69), entre os que o adapter do agente oferece, e o navegador lembra a última escolha. A explicação pronta diz com que modelo foi gerada (decisão 52).
- O pedido vira um job da fila do framework; enquanto ele roda, o passo fica "gerando", e a tela se atualiza sozinha quando a explicação fica pronta ou falha. Uma explicação que falhou mostra o motivo e pode ser pedida de novo; uma pronta pode ser gerada de novo pelo botão "Explicar de novo".
- O limite de execuções simultâneas do adapter (10.1) continua valendo.
- Os passos "movido" e "gerado" não passam pela IA.

### 10.5 Sugestão da sessão do agente

Ao criar uma revisão, o painel lista as sessões do Claude Code do repositório e sugere a mais provável. Critérios, em ordem de peso:

1. **Diretório:** a sessão rodou no caminho do repositório (ou em um worktree dele).
2. **Branch:** a sessão trabalhou na branch de origem da revisão.
3. **Arquivos:** os arquivos editados na sessão coincidem com os arquivos do diff.
4. **Tempo:** a sessão terminou perto do horário dos commits revisados.

Como a sugestão funciona (decisões 65 e 67):

- **Diretório** é condição: só entram na lista as sessões que começaram no repositório, numa subpasta ou num worktree dele. As sessões do próprio painel (explicações, chats, análises) ficam de fora.
- **Os outros critérios ordenam a lista**, cada um pesando mais que os seguintes juntos. A primeira sessão é sugerida se trabalhou na branch e editou algum arquivo do diff, ou se o último commit foi feito durante ela, ou se editou pelo menos metade dos arquivos. Só ter passado pela branch não basta: nesse caso a lista aparece sem sugestão.
- **Arquivos editados** são os das ferramentas de edição, também dos subagentes, e os citados em comandos de shell que escrevem (`sed -i`, `>`, `git add`...). A leitura dos comandos é aproximada, mas sem ela a conta erraria muito, porque os agentes escrevem boa parte do código pelo shell.

Ao abrir a revisão, o painel importa da sessão escolhida:

- **Pedidos:** o que a pessoa escreveu, sem os comandos do Claude Code (`/clear`), avisos e resultados de ferramentas. Se a sessão passou por várias branches, entram só os pedidos atendidos na branch revisada e os feitos na base logo antes deles; a tela diz quantos ficaram de fora. Se nenhum pedido foi atendido na branch, entram todos (decisão 65).
- **Plano:** o último que o agente apresentou nesses pedidos.
- **Skills:** todas as que o agente carregou na sessão.

O painel mostra a sugestão com o motivo ("mesma branch, editou 14 de 16 arquivos do diff") e o revisor confirma, escolhe outra sessão da lista ou segue sem sessão. Numa revisão de patch, que não tem branches, valem os arquivos e a data do commit que o patch traz, e a intenção importada é a da sessão inteira (decisão 88). Sem sessão, não há importação de intenção nem envio do lote por `--resume`. Nesse caso, o lote pode ser copiado como texto.

### 10.6 Chats

- Cada passo tem uma conversa, criada na primeira pergunta, e a revisão tem uma conversa global. Cada uma tem a sua sessão no Claude Code, retomada a cada pergunta (`--resume`), que nunca é a sessão que escreveu o código.
- **Contexto inicial.** A primeira pergunta de um passo leva o mesmo contexto da explicação (seção 10.3) e, se já houver, a explicação. A do chat global leva as branches, os commits e o roteiro inteiro, com o resumo dos passos já explicados; o diff não vai, e a IA o lê com `git diff` quando precisa. As perguntas seguintes levam só o texto e um lembrete de que nada pode ser alterado.
- **Resposta.** Chega aos poucos, em Markdown, com o que a IA fez no meio do texto ("Rodou `cargo test`", "Leu `src/lib.rs`"). A saída dos comandos fica a um clique (os últimos 4.000 caracteres). Uma pergunta por vez em cada conversa.
- **Correções.** Se o revisor pede uma mudança no chat, a IA diz o que mudaria e aponta o "Pedir alteração" do passo, que vai no lote.
- **Todos os passos têm chat,** inclusive os movidos e os gerados, que não têm explicação. Nos gerados o diff não vai no contexto, porque pode ser enorme.
- **Numeração.** Dividir a rodada em partes, ou voltar ao roteiro único, muda o número dos passos. A pergunta seguinte no chat global leva o roteiro de novo, com as partes e os números novos.
- Só dá para perguntar com a rodada em revisão; depois, as conversas ficam para leitura (decisão 59).
- Se o Claude Code não tem mais a sessão (ele apaga as antigas), a conversa continua numa sessão nova, que recebe o contexto e o que já foi dito.

## 11. Rodadas e o lote

- Uma rodada só fecha com todos os passos decididos: pendentes e dúvidas bloqueiam o fechamento (decisão 78). Pedidos de rodadas anteriores ainda sem avaliação também bloqueiam. Sem nenhum pedido, novo ou não atendido, fechar a rodada conclui a revisão (decisão 83).
- Ao fechar uma rodada, os pedidos de alteração e de reversão formam o lote, com os de antes que não foram atendidos em primeiro lugar (decisão 82). O revisor pode editar o texto antes de confirmar. O texto diz onde está cada pedido (símbolo, arquivo e linhas), a pasta e a branch, e o que já estava sem commit antes dele, para o agente não mexer.
- O lote é enviado retomando a sessão original do agente, na pasta em que a branch revisada está em checkout: a do repositório ou um worktree dele. Se ela não estiver em nenhum, o envio fica bloqueado, com o motivo (decisão 79). O processo é acompanhado em tempo real no painel.
- Enviado o lote, as decisões não mudam mais, e os pedidos passam para enviados assim que o agente começa. Se o agente não termina, a tela mostra o motivo, e o lote pode ser editado e enviado de novo.
- Sem sessão, ou se o revisor preferir, o lote é copiado como texto e marcado como enviado (decisão 81).
- **O agente commita as correções.** A instrução do lote pede que ele siga as convenções de commit do repositório (por exemplo, a skill `commit-conventions`, quando existir).
- Quando o agente termina, o painel verifica se ficaram alterações sem commit. Se ficaram, avisa que elas não entram na próxima rodada e oferece pedir ao agente, na mesma sessão, que as commite. O aviso diz quais arquivos já estavam assim antes do lote e, se forem só eles, não oferece o commit, porque não são do agente.
- Com tudo commitado e commits novos na branch, o painel cria uma nova rodada. Se o agente deixou alterações sem commit, ou o revisor levou o lote por conta própria, a rodada é aberta pelo botão "Abrir a rodada N" (decisão 87):
  - o diff é calculado entre o commit revisado na rodada anterior e o novo commit da branch;
  - o roteiro é montado só com o que mudou (mesmas regras de passo e ordenação);
  - cada pedido enviado e ainda não atendido recebe o status **atendido** ou **não atendido**, com link para a alteração correspondente.
- Se o agente terminou sem commits novos, não há rodada a abrir: o revisor envia o lote de novo, ou dispensa os pedidos e conclui a revisão.
- **Limitação conhecida:** o diff entre os dois commits inclui o que um merge ou rebase da base trouxer para a branch.
- Passos já aprovados não são reabertos automaticamente nesta versão.
- **Revisões com origem `.patch`:**
  - O lote é só copiado e marcado como enviado, com ou sem sessão, porque um patch não diz em que branch o agente deve commitar. O texto pede um novo patch com a mudança inteira, feito a partir do mesmo código que o anterior (decisão 88).
  - A nova rodada parte desse patch. O painel compara os dois, e só os símbolos cujo conteúdo mudou entre um e outro formam o roteiro. O que o primeiro fazia e o segundo não faz aparece desfeito (decisão 92).
  - Se o código de partida de um arquivo mudou, entram nele as alterações do novo patch que não estavam no anterior.
  - Um patch que muda o mesmo que o da rodada anterior é recusado: não há nada novo para revisar.

## 12. Mudanças grandes

Não há um limite rígido: uma mudança grande continua revisável. O painel ajuda a torná-la administrável.

### 12.1 Tamanho da revisão

O tamanho é medido em **passos revisáveis**: todos os passos, exceto os do tipo "movido" e "gerado", que ficam recolhidos e quase não custam tempo. O painel mostra no topo do roteiro uma **estimativa de tempo** de revisão. A estimativa começa com um valor fixo por passo, ponderado pelo número de linhas alteradas, e passa a usar o **histórico real do revisor**: o tempo médio que ele gasta por passo, por linguagem e por tipo de passo.

- **Valor fixo:** 40 segundos por passo mais 2 segundos por linha alterada, contando no máximo 600 linhas.
- **Histórico:** compara o tempo gasto com o valor fixo nos últimos 1.000 passos decididos, em todos os repositórios, e aplica essa proporção ao passo novo. Usa os passos do mesmo tipo e linguagem; com menos de 5 deles, os do mesmo tipo; depois, todos; sem histórico bastante, fica o valor fixo. Um passo conta no máximo 30 minutos, porque mais do que isso costuma ser a tela esquecida aberta.
- A estimativa é calculada na análise da rodada e não muda depois. Rodadas anteriores a ela não têm estimativa, e nelas só o número de passos conta para o limite.

### 12.2 Divisão em partes

Acima de um limite (padrão: **40 passos revisáveis** ou **60 minutos estimados**, configurável por repositório), o painel propõe dividir a rodada em **partes**:

- As partes vêm dos **componentes independentes do grafo de dependências**: grupos de passos que não dependem uns dos outros podem ficar em partes separadas. Os blocos e os imports acompanham os símbolos do mesmo arquivo.
- **Grupos pequenos vizinhos se juntam** numa parte só, sem passar do limite, para que haja poucas partes de tamanho parecido (decisão 93).
- Um componente que sozinho passe do limite é cortado em camadas da ordem topológica. Cada parte termina num ponto em que tudo de que ela depende já foi revisado. Um teste nunca se separa do símbolo que testa.
- Cada parte recebe um título gerado pela IA (por exemplo, "Validação de e-mail no cadastro"), que facilita retomar a revisão depois. Os títulos só são pedidos quando o revisor aceita a divisão; até chegarem, ou se falharem, a parte é conhecida pelos arquivos principais (decisão 94).
- As partes são só organização: o lote continua sendo um só por rodada, enviado quando todas as partes estiverem revisadas.

O revisor pode aceitar a divisão ou seguir com o roteiro único, e mudar de ideia enquanto a rodada estiver em revisão (decisão 95). A proposta usa os limites atuais do repositório. Em qualquer caso, o progresso fica salvo e a revisão pode ser pausada e retomada a qualquer momento.

### 12.3 Aviso para a próxima vez

Quando uma rodada passa do limite, o resumo final inclui uma observação: a mudança foi grande demais para uma revisão confortável. Na v2, isso alimenta o aprendizado: depois de algumas revisões grandes, o painel sugere uma regra para o `AGENTS.md`, por exemplo pedir que o agente entregue o trabalho em branches menores.

## 13. Modelo de dados (esboço)

- **repositories:** `id`, `name`, `path`, `default_branch`, `settings` (JSON: `max_steps` e `max_minutes`, os limites da seção 12.2), timestamps.
- **reviews:** `id`, `repository_id`, `source_type` (`branches` | `patch` | `github_pr`), `source` (JSON: base/head, nome da revisão de um patch, número do PR), `agent` (`claude_code`…), `agent_session_id` (opcional), `session_match_reason` (motivo da sugestão, ver 10.5), `intent` (JSON com os pedidos, o plano, as skills carregadas e quantos pedidos ficaram de fora), `model` (o modelo escolhido ao abrir a revisão; vazio para o padrão), `status` (`open` | `completed`), timestamps.
- **review_rounds:** `id`, `review_id`, `number`, `base_ref`, `head_ref` (commits do snapshot; nulos no modo só patch), `patch` (conteúdo do patch da rodada, no modo só patch), `diff_snapshot`, `uncommitted_files` (JSON: arquivos não commitados detectados, para o aviso), `estimated_minutes`, `split` (`accepted` | `declined`, vazio até o revisor responder à proposta de divisão), `titles_status` (`generating` | `ready` | `failed`, vazio sem divisão), `titles_error`, `numbered_at` (quando os passos mudaram de número pela última vez), `last_step_id` (o último passo que o revisor abriu com a rodada em revisão, para retomar dali), `status` (`analyzing` | `in_review` | `batch_sent` | `closed` | `failed`, este quando a análise não consegue ler a mudança), `adherence` (JSON com o resumo, o que não foi feito, o que não foi pedido, os passos de cada item e o modelo), `adherence_status` (`generating` | `ready` | `failed`, vazio até o revisor pedir), `adherence_error`, `evaluation_status` (`generating` | `ready` | `failed`, vazio quando não há pedidos anteriores a conferir), `evaluation_error`, timestamps. O resumo da rodada é contado a partir das decisões, sem coluna própria.
- **round_parts:** `id`, `round_id`, `position`, `title` (gerado pela IA; vazio até ela responder), timestamps. Existe só enquanto a divisão em partes está aceita.
- **steps:** `id`, `round_id`, `part_id` (opcional), `position`, `kind` (`symbol` | `hunk` | `cycle_group` | `moved` | `generated`), `language`, `file_path`, `symbol_name`, `symbol_kind` (inclui `vue_template`), `change_type` (`added` | `modified` | `deleted` | `moved` | `renamed`), `diff`, `lines_changed`, `tests_step_id` (para testes encaixados), `previous_file_path` e `previous_symbol_name` (onde estava e como se chamava um símbolo movido), `explanation` (JSON com o resumo, as notas por inserção e por deleção, os impactos, os caminhos das convenções que valem para o passo e o modelo que a gerou), `explanation_status` (`generating` | `ready` | `failed`, vazio até o revisor pedir), `explanation_error` (o motivo de uma falha), `decision` (`pending` | `approved` | `change_requested` | `doubt` | `revert_requested`), `time_spent_seconds` (alimenta a estimativa da seção 12.1), `estimated_seconds` (a estimativa do passo, feita na análise), timestamps.
- **step_dependencies:** `step_id`, `depends_on_step_id`.
- **step_links:** `id`, `step_id`, `direction` (`caller` | `callee`), `file_path`, `symbol_name`, `symbol_kind`, `line`, `linked_step_id` (o passo do símbolo ligado, quando ele mudou na rodada). Quem chama e quem é chamado de cada passo, inclusive símbolos sem alteração; para um símbolo removido, quem chama são as referências restantes (seção 8.6).
- **convention_findings:** `id`, `step_id`, `skill_path` (o documento em que a regra está: uma skill, um comando, o `AGENTS.md` ou o `CLAUDE.md`), `rule`, `message`, `skill_loaded_by_agent` (bool; vazio sem sessão, ou quando a regra não é de uma skill).
- **change_requests:** `id`, `step_id`, `kind` (`change` | `revert`), `body`, `status` (`pending` | `sent` | `addressed` | `not_addressed` | `dismissed`; é a palavra final do revisor), `evaluated_in_round_id` (a última rodada que conferiu o pedido), `evaluation` (JSON com a opinião da IA: se foi atendido, a nota, os passos e o modelo), timestamps.
- **deliveries:** `id`, `round_id`, `kind` (`batch` | `commit`, o pedido de commit das sobras), `body` (o texto enviado), `model` (vazio para o padrão do agente), `status` (`sending` | `done` | `failed` | `by_hand`, quando o próprio revisor levou o lote ao agente), `content` e `events` (o que o agente escreveu e fez, como em `messages`), `error`, `uncommitted_before` (JSON: os arquivos sem commit antes do primeiro envio da rodada), timestamps. O que a rodada entregou à sessão do agente.
- **conversations:** `id`, `review_id`, `step_id` (nulo = chat global), `agent_session_id` (a sessão do chat, retomada a cada pergunta), timestamps.
- **messages:** `id`, `conversation_id`, `role` (`user` | `assistant`), `content` (Markdown, nas respostas), `events` (JSON: o que a IA fez, com o tipo, o comando ou o arquivo, a saída dos comandos, o status e a posição no texto), `status` (`generating` | `ready` | `failed`), `error` (o motivo de uma falha), `model` (o que responde), timestamps.
- **agent_runs:** `id`, `review_id` (nulo nas execuções fora de uma revisão, como o teste do diagnóstico), `purpose` (`explain` | `conventions` | `intent` | `chat` | `evaluate_requests` | `apply_batch` | `title_parts` | `diagnostic`), `status` (`queued` | `running` | `succeeded` | `failed`), `command` (sem o prompt), `session_id` (a sessão do agente, para retomar), `log` (a saída do agente, sem o texto parcial), `error` (o motivo da falha), `started_at`, `finished_at`, timestamps.

## 14. Versões

### v1

- Origens: branch contra branch (só commits, com aviso de alterações não commitadas) e arquivo `.patch` (modo só patch).
- Linguagens: Rust, PHP, TypeScript e Vue (`<script>` e `<template>`).
- Roteiro por símbolo, ordenado por dependência, com testes encaixados, ciclos agrupados, movidos e gerados recolhidos.
- Estimativa de tempo e divisão em partes para mudanças grandes.
- Explicações sob demanda, com o modelo escolhido pelo revisor.
- As quatro decisões; chat por passo e chat global; a IA pode executar comandos, mas nunca edita.
- Sugestão da sessão do Claude Code, importação da intenção e das skills carregadas, e análise de aderência.
- Checagem de convenções contra `AGENTS.md` e skills; aba de skills somente leitura.
- Lote enviado ao Claude Code com `--resume`; o agente commita; rodadas mostrando só o que mudou, com status dos pedidos.
- Atalhos de teclado.
- Histórico por repositório.

### v2

- Pull request do GitHub como origem (somente leitura).
- Comando no terminal para abrir uma revisão (ex.: `review-workspace start` dentro do repositório).
- **Aprendizado:** detectar correções repetidas entre revisões, e revisões grandes demais, e sugerir uma nova regra para uma skill ou para o `AGENTS.md`. Se aprovada, a regra vai no lote para o agente aplicar.
- Adapters de Codex e Gemini CLI.

### Ideias para depois

- Language servers para um grafo de dependências mais preciso.
- Reabrir passos aprovados que dependem de algo que mudou em uma nova rodada.
- Pontuação de risco.

## 15. Registro de decisões

| # | Questão | Decisão |
| --- | --- | --- |
| 1 | Alterações não commitadas entram na revisão? | Não. Só o que está commitado, com aviso quando houver alterações não commitadas. O agente commita as correções do lote (seções 7 e 11). |
| 2 | Como vincular a sessão do agente? | O painel sugere a sessão mais provável, com o motivo; o revisor confirma ou troca (seção 10.5). |
| 3 | A análise de `.vue` cobre o `<template>`? | Sim: o template é um passo próprio, que depende do script e dos componentes filhos (seção 8.3). |
| 4 | Como analisar um `.patch`? | Só com o conteúdo do patch, com selo "modo só patch" na revisão (seção 8.4). |
| 5 | O que fazer com mudanças grandes? | Estimativa de tempo, divisão em partes pelo grafo de dependências a partir de 40 passos ou 60 minutos, e aviso no resumo (seção 12). |
| 6 | Como atualizar a tela em tempo real? | Server-Sent Events, no lugar do Reverb, que exigiria um servidor de WebSockets à parte sem ganho para um usuário só (seção 5). |
| 7 | Como cuidar do conforto visual, já que a revisão dura horas? | Paleta neutra quente com contraste de pelo menos 4,5:1 no texto, ícones Lucide e escala tipográfica fixa. O revisor escolhe o tema, a fonte da interface, a fonte e o tamanho do código e as ligaduras na área Aparência (seção 9). As fontes são empacotadas com o app, sem CDN. As fontes de código oferecidas têm ligaduras (o Geist Mono, sem elas, foi trocado pelo Fira Code). |
| 8 | Como ir de uma área do painel para outra pelo teclado? | `Ctrl+K` (`⌘K` no Mac) abre uma paleta no estilo das IDEs, com as páginas do painel, busca sem acentos, setas e `Enter`. Por usar modificador, funciona mesmo com o foco num campo de texto (seção 9.1). |
| 9 | A barra lateral pode ser fechada? | Sim, pelo botão ao lado da marca ou por `Ctrl+B` (`⌘B` no Mac), para dar mais espaço ao código. Fechada, ela some por completo, e um botão no canto superior esquerdo a reabre, aparecendo só depois que ela termina de fechar. O estado fica salvo no navegador (seção 9.1). A tela de revisão é exceção (decisão 68). |
| 10 | Como o cadastro de repositório sugere o nome e a branch padrão? | Ao sair do campo de caminho, o painel lê a pasta e preenche o nome (nome da pasta) e a branch padrão (a do `origin/HEAD`, ou `main`/`master`), que o revisor pode alterar antes de salvar. Um nome digitado pelo revisor não é sobrescrito. O caminho precisa ser a raiz de um repositório git com working tree; erros de caminho aparecem já ao sair do campo (seção 9). |
| 11 | Como o revisor escolhe a branch padrão do repositório? | Numa lista com as branches do repositório, locais e remotas (`origin/main`), lidas pelo gix. Só é aceita uma branch que existe no repositório. |
| 12 | O caminho de um repositório cadastrado pode ser alterado? | Sim, na edição, com as mesmas validações do cadastro, para o caso de a pasta ter mudado de lugar. |
| 13 | Arquivos não rastreados entram no aviso de alterações não commitadas? | Sim. O aviso lista os arquivos modificados, apagados e staged e também os novos não rastreados; os ignorados pelo `.gitignore` ficam de fora (seção 7). |
| 14 | Como a lista de revisões se organiza "por repositório"? | Na página do repositório, primeiro as abertas e depois as concluídas, mais recentes primeiro. Antes havia uma lista única, com abas, que saiu (decisão 107). Cada revisão mostra uma barra com os passos decididos da rodada mais recente, ou que a análise está em andamento ou falhou. |
| 15 | A nova revisão sugere a branch de origem? | Sim: a branch em checkout no repositório, quando é diferente da base. A base sugerida é a branch padrão do repositório. O revisor pode trocar as duas. |
| 16 | Pode haver duas revisões abertas do mesmo par de branches? | Sim. Cada revisão tem o seu próprio snapshot, e o revisor decide. |
| 17 | O que acontece com as revisões ao remover um repositório do painel? | Saem junto com ele (revisões e rodadas). O modal de confirmação avisa quantas revisões saem. Os arquivos no disco continuam intocados. |
| 18 | Um `impl`, `trait` ou `mod` novo ou removido por inteiro ganha um passo além dos seus itens? | Não: é só o invólucro, e os itens têm passos próprios. O contêiner ganha passo quando muda o que ele declara fora dos itens, ou quando não tem item com passo (seção 8.1). |
| 19 | Mudar só linhas em branco entre símbolos gera passo? | Não, salvo quando é a única mudança do arquivo, que então vira um bloco para não sumir do roteiro (seção 8.1). |
| 20 | O que acontece quando a análise de uma rodada falha? | A rodada passa para o status `failed` e a página da revisão avisa que não foi possível analisar a mudança. A análise é refeita ao abrir uma nova revisão (seção 13). |
| 21 | Como se reconhece um arquivo gerado? | Por uma lista de lockfiles conhecidos, por `public/build/` e pelo atributo `linguist-generated` no `.gitattributes` lido do commit revisado; o atributo explícito vale mais que a lista (seção 8.1). |
| 22 | Onde fica a tela de três colunas? | Em uma página própria por passo, `/reviews/{revisão}/steps/{passo}`, o que faz a URL refletir o passo atual. A página da revisão continua como visão geral (metadados, aviso de não commitados, arquivos alterados e roteiro) e leva à tela com "Começar a revisão", que abre o primeiro passo pendente, ou "Continuar a revisão", que volta ao último passo aberto (seção 9 e decisão 98). |
| 23 | Passos gerados também recebem decisão? | Sim, como qualquer passo, e contam no progresso da rodada. Só o diff vem recolhido, com um botão para mostrá-lo (seção 9). |
| 24 | Como se desfaz ou troca uma decisão? | Enquanto a rodada está em revisão, basta decidir de novo. Escolher de novo a decisão já marcada (`a` ou `d`, ou o botão) ou usar "Desfazer" volta o passo para pendente. Cada passo tem no máximo um pedido pendente: trocar ou desfazer a decisão apaga o pedido, e pedir de novo substitui o texto. Pedir alteração exige texto; pedir reversão aceita texto vazio. |
| 25 | `u` vai para onde? | Para o próximo passo pendente depois do atual, voltando ao início do roteiro se não houver nenhum adiante. Passos com dúvida não contam como pendentes (seção 9.1). |
| 26 | Como se conta o tempo por passo? | O navegador soma só os segundos com a aba visível e envia ao servidor ao trocar de passo, ao esconder ou fechar a aba e a cada 30 segundos. O servidor só aceita tempo de rodadas em revisão (seção 12.1). |
| 27 | Onde se escreve o texto de um pedido de alteração ou reversão? | Em um painel fixo na base da coluna central, e não em um modal: o diff continua visível e rolável enquanto o revisor escreve. `Ctrl+Enter` salva e `Esc` cancela; trocar de passo fecha o painel (seção 9.1). |
| 28 | Sobre o que se monta o visual do painel? | Sobre a biblioteca [Liquid Glass](https://liquidglass.onemorethink.dev/docs) (vidro em WebGL2, MIT), que só existe para React 19. Por isso o frontend saiu do Vue 3 para o React 19, e a biblioteca é usada como foi feita: copiada sem edição para `resources/js/components/liquid-glass/` (commit `eb79ea7` do repositório `bilalgursen/liquid-glass`), com `@ui-sdk/core` e `@ui-sdk/react` fixados na versão que ela pede. Ela é personalizada só pelo que ela expõe (props, classes, `--glass-tint` e a camada `GlassLayer`), com a intensidade definida na decisão 63. O vidro fica nos controles (botões, grupos de botões, abas, campos, seletores, interruptor, diálogos e avisos); painéis, listas, cartões e o diff não são de vidro. Para que controles e painéis pareçam um sistema só, a tela segue a receita da biblioteca: a barra lateral e o conteúdo são painéis arredondados (24 px) que flutuam a 12 px um do outro sobre uma luz ambiente sutil (manchas suaves no azul do destaque e no tom quente da paleta), que aparece de leve através dos painéis; a barra lateral deixa passar mais luz que o conteúdo. A página da barra lateral em uso leva a mesma lente das abas, e os cartões dentro dos painéis usam cantos de 20 px. O seletor com busca (branches) é um combobox do UI SDK, porque o `GlassSelect` não tem busca. Os ícones continuam Lucide e a paleta quente continua a mesma (decisão 7). |
| 29 | O que o atributo `data-theme` guarda? | Sempre o tema em uso, `light` ou `dark`, porque a biblioteca de vidro lê o tema por ele. A preferência do revisor, inclusive "Sistema", fica salva no navegador; com "Sistema", o painel acompanha a troca de tema do sistema sem recarregar. |
| 30 | Como se desenham listas, cards e etiquetas dentro dos painéis? | No estilo de lista agrupada da Apple, que fala a língua do vidro: um bloco arredondado de preenchimento translúcido, sem borda, com separadores recuados que começam onde o texto começa. A linha que abre algo destaca como uma pílula dentro do bloco (como os itens dos menus de vidro) e afunda de leve ao ser pressionada. Ícones ficam num quadrado arredondado no tom suave do destaque, e etiquetas (tipo de mudança, branch, status) viram pílulas sem borda. Os cards do início usam o mesmo material, sem vidro, que a biblioteca reserva aos controles. |
| 31 | Cadastro e edição de repositório têm páginas próprias? | Não: abrem num diálogo sobre a página, que é mais fluido. As rotas `create` e `edit` saem do resource. Salvar volta para a página de onde o diálogo foi aberto (a lista de repositórios, ou a página sob a nova revisão quando ainda não há repositório) e avisa com um toast. Na edição, o diálogo lê o caminho ao abrir para listar as branches. |
| 32 | Como os botões agrupados respondem ao ponteiro? | Cada botão de um grupo de vidro responde com luz própria, porque o corpo do grupo é um vidro só e não diz qual botão está sob o cursor: um brilho suave que acompanha o ponteiro, e uma pressão que afunda o botão e volta com um pequeno repique. A escolha marcada (a decisão do passo, a aba atual) descansa num preenchimento fixo. A troca entre Abertas e Concluídas das revisões usa esse mesmo grupo de botões, em vez das abas do kit, para parecer com o resto dos botões. O efeito é desenhado a partir da cor do texto, então vale nos dois temas. |
| 33 | Duas revisões podem ter a mesma base e a mesma branch de origem no mesmo repositório? | Não. Abrir uma revisão com um par (base, origem) que já tem revisão no repositório, aberta ou concluída, é recusado com um erro na branch de origem. Para rever a mesma branch depois de novas correções, o caminho é uma nova rodada da revisão existente, não uma revisão duplicada. A checagem fica na action que abre a revisão, porque a origem é uma coluna JSON. Mesma origem contra outra base, ou outro repositório, é outra revisão. |
| 34 | Como se mostra um grupo cíclico, que pode ter símbolos de arquivos diferentes? | Como um único passo do tipo `cycle_group`, com `symbol_name` listando os membros, `file_path` do primeiro e o diff dos membros em seções por arquivo (`diff --git a/x b/x`). A tela mostra uma nota explicando o ciclo e o diff com o nome de cada arquivo (seção 8.2). |
| 35 | Onde ficam os passos que não são de símbolo na ordem por dependência? | Onde a ordem de arquivo os põe. Eles não entram no grafo, então só os símbolos mudam de lugar para respeitar as dependências (seção 8.2). |
| 36 | O que conta como teste, e onde ele entra? | Funções com atributo `test`, módulos `#[cfg(test)]` ou `tests` e arquivos em `tests/`. Cada teste vem logo depois do último símbolo que usa, e o que não usa nenhum vai para o fim (seção 8.2). |
| 37 | A "dependência" é exata? | Não: é heurística, por nome, `use` e caminho de módulo, e prefere não ligar a ligar errado (nome ambíguo não gera dependência), para que falsos ciclos não juntem passos sem necessidade (seção 8.5). |
| 38 | Como o cadastro abre o explorador de arquivos para escolher a pasta? | O navegador não entrega o caminho absoluto de uma pasta escolhida (só o nome), mas o painel roda na máquina do revisor. Por isso o botão ao lado do campo de caminho pede ao servidor que abra o seletor de pastas nativo (`zenity` e, na falta dele, `kdialog`, pelo módulo `process`, com os argumentos em lista) e devolve a pasta escolhida, que preenche o campo e é lida como se tivesse sido digitada. O seletor abre na pasta já digitada. Cancelar não muda nada. Sem nenhum dos dois instalados, o campo mostra o erro e o caminho continua podendo ser digitado. |
| 39 | Como os testes escritos como chamada (`describe`/`it`/`test` do Jest e do Vitest, `test()`/`it()` do Pest) viram passos? | Cada `it()`/`test()` é um passo, nomeado pela descrição e pelas dos `describe` em volta (`cart › adiciona um item`), e entra logo depois do que testa. O `describe` é só o invólucro, como o `mod tests` do Rust: tem passo próprio quando muda o seu código (como um `beforeEach`), não quando só envolve testes novos (seção 8.1). |
| 40 | Uma classe nova ou removida inteira (PHP ou TypeScript) ganha passo além dos métodos? | Sim. Classe, interface, trait e enum criados ou removidos sempre têm passo próprio, antes dos métodos, porque o cabeçalho (`extends`, `implements`) sumiria do roteiro. Alterados, só ganham passo quando muda algo fora dos métodos, como o `impl` da decisão 18 (seção 8.1). |
| 41 | `const` com arrow function não exportada é símbolo? | Sim. Toda `const x = () => ...` ou `const x = function ...` no topo do arquivo é uma função, exportada ou não, como já é `function x()`. Campos de classe com arrow function são métodos (seção 8.1). |
| 42 | O que do `<script>` de um componente Vue vira passo? | Funções, `computed`, `watch`/`watchEffect`, `defineProps` (também com `withDefaults`), `defineEmits` e as chamadas de composable no topo do script (`const cart = useCart()`, `const { items, add } = useCart()`). `ref`, `reactive` e as outras `const` ficam como bloco. O template depende das chamadas de composable quando usa o que elas declaram (seção 8.3). |
| 43 | De que passos do filho depende o template do pai que o renderiza? | Do que mudou entre as props, os emits e o template do filho. Assim o roteiro segue script do filho → template do filho → template do pai (seção 8.3). |
| 44 | Como se chamam os passos de um componente Vue no roteiro? | Com nomes de código: `CartItem <template>`, `CartItem.props`, `CartItem.emits`, `watch(items)` (pelo que observa) e o nome da variável para `computed` e composables (`total`, `{ items, add }`). As etiquetas são Template, Props, Emits, Computed, Watch e Composable (seção 8.3). |
| 45 | Componentes da Options API entram na análise? | Não na v1: o `export default { ... }` (ou `defineComponent`) vira bloco, e o `<template>` continua sendo um passo que depende dos filhos importados (seção 8.3). |
| 46 | Como se reconhece um símbolo movido ou renomeado sem alteração? | Um símbolo removido e um criado, da mesma linguagem e do mesmo tipo, com o mesmo código depois de ignorar a indentação, os espaços, as linhas em branco e o próprio nome, viram um passo do tipo movido, se nenhum outro símbolo servir de par. `renamed` quando o nome mudou, `moved` quando só o lugar mudou. O passo vem recolhido em uma linha, com o diff a um clique, e guarda o arquivo e o nome antigos (seção 8.1). |
| 47 | Quando um símbolo movido com alteração vira um passo só? | Quando o removido e o criado têm o mesmo nome e tipo, nenhum outro símbolo removido ou criado tem esse nome, e pelo menos metade das linhas se mantém. O passo é `modified`, no lugar novo, com uma nota de onde estava e o diff da versão antiga para a nova. Renomear e alterar juntos não é reconhecido, para não juntar símbolos que só se parecem (seção 8.1). |
| 48 | E um símbolo que só mudou de posição no mesmo arquivo? | É movido, desde que o código seja idêntico linha a linha. O git escolhe o que mostrar como movido: costuma manter o símbolo maior no lugar e mover os menores (seção 8.1). |
| 49 | Como se mostram as referências que ainda apontam para um símbolo removido? | Num alerta no passo, com cada símbolo do `head_ref` que ainda o usa, o arquivo e a linha em que esse símbolo começa (não a linha exata do uso), e um link para o passo dele quando também mudou. A busca é a mesma resolução heurística da ordenação, sobre todo o código analisável do `head_ref`; `use`/`import` soltos, fora de símbolos, não entram (seção 8.6). |
| 50 | Como se navega por quem chama e quem é chamado? | Por duas cápsulas no topo da coluna central, ao lado do "depende de", que abrem menus com nome, arquivo e linha. Os símbolos alterados levam ao passo; os sem alteração ficam esmaecidos, sem navegação. Os métodos de um tipo não contam como quem chama o tipo, nem o tipo como chamado por eles, e um `impl` não conta como quem chama. No passo de um símbolo removido, "quem chama" dá lugar ao alerta de referências restantes (seção 9). |
| 51 | As explicações são geradas para todos os passos, em segundo plano? | Não: o revisor pede a de cada passo que quiser. Na T14 elas chegaram a ser automáticas, e isso foi desfeito antes do merge: ao abrir a revisão, a IA só começa sozinha o que aparece na página da revisão (a aderência, decisão 66); na tela do passo, quem decide o que ela analisa é o revisor. Assim só se gastam tokens com o que ele julga necessário (seção 10.4). |
| 52 | Que modelo de IA explica um passo? | O que o revisor escolhe no select "Modelo da IA" da coluna da IA, o mesmo seletor dos outros formulários do painel, entre os apelidos que o adapter oferece (no Claude Code: Sonnet, o padrão, Haiku, Opus e Fable). O navegador lembra a última escolha, e a explicação guarda o modelo que a gerou (seção 10.4). |
| 53 | O que a IA recebe para explicar um passo? | O diff do passo, com os trechos identificados, e 15 linhas em volta de cada parte alterada, em vez do arquivo inteiro antes e depois. Se precisar de mais, ela lê o arquivo no commit revisado com `git show`. A resposta é proporcional à mudança: uma frase para um import ou uma linha de configuração. Só pedir isso no prompt não bastou nos testes com o Haiku, então o schema da saída também limita o tamanho dos textos pelo número de linhas alteradas (seção 10.3). |
| 54 | Como a tela sabe que uma explicação ficou pronta? | Por Server-Sent Events: a página abre `/reviews/{revisão}/events`, e o servidor olha os status das rodadas e das explicações da revisão a cada segundo e envia o que mudou. O trabalho roda no worker da fila, outro processo, então o servidor lê o banco em vez de receber os eventos em memória. O mesmo stream substitui o polling da análise (seção 5). |
| 55 | O revisor vê só o diff do passo ou o arquivo inteiro? | O arquivo inteiro: só o diff não mostrava o que vem antes e depois da mudança. O arquivo aparece na versão nova, com as linhas do passo destacadas como no diff e o resto como contexto, numa caixa com rolagem própria que abre na primeira mudança, para o cabeçalho e as decisões ficarem à vista. As mudanças de outros passos no mesmo arquivo aparecem sem destaque, porque cada uma é revisada no seu passo. Sem os commits (revisão de `.patch`, repositório que mudou de lugar), a página mostra só o diff (seção 9). |
| 56 | Dá para revisar o código em tela cheia? | Sim, pelo botão ao lado do código ou pela tecla `f`. O código ocupa a tela inteira e o navegador entra em tela cheia; se o navegador recusar, o código ocupa a janela. Uma barra no topo traz o nome do passo, as decisões, a navegação entre as mudanças do passo e entre os passos, e o botão de sair. Os atalhos continuam valendo, o pedido de alteração abre embaixo do código, e trocar de passo mantém a tela cheia. `n` e `p` levam à próxima mudança e à anterior, também fora da tela cheia; o contador de mudanças só aparece quando o passo tem mais de uma. |
| 57 | A IA pode rodar qualquer comando de shell durante a revisão? | Sim. As ferramentas de edição são negadas pelo perfil, e o prompt proíbe alterar arquivos e o git, mas os comandos não são filtrados: assim a IA roda os testes de qualquer projeto. Um comando de shell ainda consegue escrever, e isso é aceito. Foram avaliadas uma lista de comandos permitidos, que barraria também testes fora dela, e o sandbox do Claude Code, que no Ubuntu depende de um ajuste no AppArmor (seção 10.1). |
| 58 | Que modelo responde no chat? | O do mesmo select "Modelo da IA" da coluna, que vale para a explicação e para os chats. Dá para trocar no meio da conversa: a sessão continua, e cada resposta guarda o modelo que a escreveu (seção 10.6). |
| 59 | Quando dá para perguntar no chat? | Enquanto a rodada está em revisão, como as decisões e as explicações. Depois, as conversas continuam visíveis, só para leitura (seção 10.6). |
| 60 | Como o texto da resposta chega aos poucos? | O worker salva a resposta no banco a cada 250 ms enquanto a IA escreve, e o stream da revisão lê o banco no mesmo ritmo enquanto houver uma resposta em andamento, enviando a mensagem inteira a cada mudança. Uma página que perde um evento se acerta no próximo (seção 5). |
| 61 | As colunas da tela de revisão têm largura fixa? | Não. O revisor arrasta a linha entre duas colunas, ou usa as setas do teclado com a linha em foco, e um duplo clique devolve a coluna lateral ao tamanho original. Cada coluna tem um limite, para nenhuma sumir, e o navegador lembra as larguras, que valem para todos os passos e revisões. |
| 62 | Como a tela aguenta uma mudança com centenas de passos? | O roteiro, na visão geral e na tela do passo, desenha só as linhas à vista e algumas em volta. A busca do navegador (`Ctrl+F`) só encontra os passos desenhados. No código, uma linha com 2.000 caracteres ou mais, comum em arquivos minificados, aparece sem cores. |
| 63 | Quão forte é o visual de vidro? | Discreto: do vidro fica o movimento, não o brilho. O relevo, o reflexo e a transparência no máximo destoavam das listas, dos cartões e do código. Em repouso, todo controle neutro (botão, grupo, campo, seletor) é a mesma cápsula plana, na cor da paleta e com um contorno fino; ao usar, ele continua inchando, cedendo à pressão, esticando ao ser puxado e soltando a gota de limpar o campo, e a lente das abas continua viajando. Os valores ficam num só lugar (`resources/js/glass.ts`), e as cores, nos tokens `control` de `app.css`. Botões e campos têm 40 px (32 px nas linhas compactas). Diálogos são quase opacos, com os botões na cor de destaque do painel em vez do azul da Apple. Os menus e as listas dos seletores usam uma só superfície opaca, que abre com mola, no lugar do vidro que escorria do botão. Os cantos seguem uma escala única: 24 px nos painéis, 20 px em cartões e menus, 14 px nas linhas. |
| 64 | A nova revisão tem página própria? | Não: abre num diálogo sobre a página atual, como o cadastro de repositório (decisão 31), pela página do repositório ou pelo cartão dele na página inicial, com ele já escolhido, pela tecla `n` ou pelo `Ctrl+K`. A rota `create` sai do resource, e o diálogo lê os repositórios e as branches em `/review-form` cada vez que abre, porque o agente pode ter criado uma branch desde a última vez. Sem nenhum repositório, ele oferece o cadastro e continua dali. Abrir a revisão leva à página dela; um erro aparece no próprio diálogo. |
| 65 | Que pedidos entram na intenção quando a sessão passou por várias branches? | Só os da branch revisada, e os feitos na base logo antes de o trabalho nela começar, com a contagem dos que ficaram de fora. Com a sessão inteira, um pedido sobre outra branch apareceria na análise de aderência como não feito (seção 10.5). |
| 66 | A análise de aderência roda sozinha a cada rodada? | Só na rodada 1 (decisão 85), assim que o roteiro fica pronto, se a revisão tem uma sessão do agente, com o modelo escolhido no diálogo "Nova revisão". Isso reverte a escolha feita na T13, quando ela era pedida para poupar tokens e não havia um modelo definido ao abrir a revisão. O botão continua, para refazer com outro modelo ou depois de uma falha. Ela só lê, então o diff dos passos vai no prompt, até 160.000 caracteres; se não couber tudo, a tela diz quantos passos a IA não viu (seção 10.2). |
| 67 | Como saber que arquivos uma sessão editou? | Pelas ferramentas de edição e pelos caminhos citados em comandos de shell que escrevem. Só com as ferramentas de edição, a sessão que fez a T10 teria 10 dos 25 arquivos do diff; com os comandos, tem os 25 (seção 10.5). |
| 68 | A barra lateral aparece na tela de revisão? | Não por padrão: a tela em que se revisa um passo abre sempre com ela fechada, para dar espaço às três colunas. O revisor pode abri-la ali, e ela continua aberta de um passo para o outro até ele sair da tela. Isso não muda a preferência salva, que vale para as outras páginas (seção 9). |
| 69 | Onde se escolhe o assunto do chat e o modelo da IA? | No rodapé da caixa de pergunta, como nas extensões de IA das IDEs e no app do Claude, em vez das abas e do select no topo da coluna, que tiravam espaço da explicação e da conversa. O modelo continua valendo também para as explicações. Ao trocar o assunto por ali, o texto já digitado vai junto, a não ser que a outra conversa tenha um rascunho próprio (seção 9). |
| 70 | Dá para excluir uma revisão? | Sim, pela página do repositório ou pela página da revisão, com um diálogo de confirmação. A exclusão é definitiva e leva as rodadas, os passos, as decisões, os pedidos, as conversas e as execuções da IA; o repositório, as branches e a sessão do agente não mudam. Fica bloqueada enquanto a rodada está em análise ou a IA está respondendo num chat, para nenhuma tarefa gravar no que já não existe. A análise de aderência, que começa sozinha, e as explicações não bloqueiam: o que estiver em andamento é descartado ao terminar. O lote em execução também bloqueia, porque o agente está editando o repositório. Serve também para refazer uma revisão aberta com a branch ou a sessão errada, já que só pode haver uma por par de branches (seção 9). |
| 71 | A checagem de convenções é uma execução à parte? | Não: sai na mesma execução da explicação, que já tem o diff e o contexto do passo. Assim cada passo custa uma execução, e não duas, e as duas ficam prontas juntas (seção 10.4). |
| 72 | O que conta como convenção do repositório revisado? | O `AGENTS.md` e o `CLAUDE.md` da raiz, as skills de `.agents/skills` e `.claude/skills` e os comandos de `.claude/commands`, lidos no commit revisado, e não na pasta. Um documento que só repete ou importa outro aparece uma vez. A IA aponta só o descumprimento claro de uma regra escrita, nas linhas que o passo mudou (seções 9 e 10.3). |
| 73 | Onde se leem as skills? | Num diálogo largo sobre a tela, com a lista e o conteúdo lado a lado, para o revisor consultar uma regra sem perder o lugar no código. Uma aba na coluna da IA seria estreita para textos longos e voltaria a ocupar o espaço que a decisão 69 liberou (seção 9). |
| 74 | A análise que começa sozinha atrasa o que o revisor pede? | Não. A aderência deixa sempre livre uma das execuções simultâneas, para uma explicação ou uma pergunta feita logo ao abrir a revisão não esperar por ela, a não ser que o limite seja de uma só (seção 10.1). |
| 75 | Como a página da revisão se organiza? | Em duas colunas: a mudança (arquivos alterados e roteiro) à esquerda e o que se sabe sobre ela (avisos, intenção e aderência) à direita. Em uma coluna só, a intenção empurrava o roteiro para baixo. As linhas do roteiro ficaram mais compactas para caber: o tipo e o número de linhas dividem uma coluna, e a decisão vira só o ícone quando falta largura (seção 9). |
| 76 | Como o painel mostra que algo está carregando? | Sempre do mesmo jeito, no estilo Liquid Glass. Uma área à espera do conteúdo (roteiro, explicação, aderência, skills, teste do agente) mostra uma gota de vidro com uma luz correndo pela borda, o que está sendo feito e o esboço do que vai aparecer. Um botão, um seletor ou uma linha mostra só o anel de luz. O roteiro e a aderência começam a carregar juntos, mesmo que a análise de aderência só comece de fato com o roteiro pronto. Um resultado que chega diante do revisor entra com animação: os blocos saem de um desfoque, um depois do outro, e uma luz atravessa o cartão uma vez; o que já estava pronto ao abrir a página não anima. Com movimento reduzido no sistema, tudo fica parado. |
| 77 | Onde ficam o resumo da rodada, o lote e o acompanhamento do agente? | Numa página própria, `/reviews/{revisão}/batch`, com espaço para o texto do lote e para o que o agente faz, e uma URL que sobrevive a recarregar. "Fechar a rodada" aparece na página da revisão e na tela do passo quando não há mais passos pendentes; abrir a página não fecha nada (seção 9). |
| 78 | Passos pendentes também impedem o fechamento da rodada? | Sim, como as dúvidas. A rodada seguinte só mostra o que mudou, então um passo sem decisão não voltaria a aparecer. A página lista os que faltam, com um link para cada um (seção 11). |
| 79 | E se a branch revisada não estiver em checkout na pasta do repositório? | O painel usa o worktree em que ela estiver. Se não estiver em nenhum, o envio fica bloqueado e a tela diz em que branch a pasta está: o agente commita no que estiver em checkout, e trocar a branch por conta própria mexeria na pasta do revisor (seção 11). |
| 80 | Com que modelo o agente aplica o lote? | O de um select na própria página, lembrado à parte do modelo das explicações, que pode ser leve demais para escrever código. Começa em "Padrão do Claude Code", que não força nenhum. O pedido de commit das sobras usa o mesmo modelo do lote (seção 11). |
| 81 | Como a rodada segue quando o próprio revisor leva o lote ao agente? | Ele copia o texto e usa "Marcar como enviado", que fecha a rodada para novas decisões, como no envio pelo painel. O botão aparece quando não há sessão, ou depois de copiar, para o caso de o Claude Code não ter mais a sessão. O painel não acompanha esse trabalho (seção 11). |
| 82 | O que acontece com um pedido não atendido? | Volta sozinho no próximo lote e impede concluir a revisão. O revisor pode corrigir à mão a avaliação da IA ou dispensar o pedido, que então deixa de ser cobrado. O que ele corrigiu não muda numa nova avaliação (seção 11). |
| 83 | Quando a revisão é concluída? | Ao fechar uma rodada sem nenhum pedido, novo ou por atender: o botão da página de fechamento passa a ser "Concluir a revisão". Também dá para concluir depois de um lote que não gerou commits, desde que os pedidos tenham sido dispensados (seção 11). |
| 84 | Dá para continuar uma revisão concluída? | Sim. Se a branch ganhar commits, "Abrir a rodada N" mostra só o que é novo, e a revisão volta para Abertas. É o caminho que a decisão 33 previa, em vez de uma revisão duplicada (seção 7). |
| 85 | A aderência roda nas rodadas seguintes? | Não. Um diff só com correções não diz se o conjunto atende à intenção, e quase tudo apareceria como não feito. Nelas, a avaliação dos pedidos ocupa o lugar; a aderência da rodada 1 continua visível na rodada 1 (seção 9). |
| 86 | Com que modelo os pedidos são avaliados? | Com o escolhido em "Nova revisão", guardado na revisão (`reviews.model`); nas revisões anteriores a essa coluna, com o padrão. Ao pedir a avaliação de novo, o revisor escolhe o modelo. A IA só lê, em segundo plano (seção 10.2). |
| 87 | Quando a próxima rodada se abre sozinha? | Quando o agente termina com commits novos e sem deixar nada fora de commit. O que já estava sem commit antes do lote não conta. Nos outros casos, inclusive no lote levado à mão, o revisor a abre quando a branch estiver pronta (seção 11). |
| 88 | Uma revisão de `.patch` usa a sessão do agente? | Sim, para a intenção e a aderência, sugerida pelos arquivos e pela data do patch. O lote é só copiado e marcado como enviado: um patch não diz em que branch o agente deve commitar (seções 8.4, 10.5 e 11). |
| 89 | Como se chama uma revisão de `.patch`? | Pelo campo Nome, já preenchido com o assunto do commit ou o nome do arquivo e editável antes de abrir (seção 8.4). |
| 90 | E se o mesmo patch já foi revisado? | Só um patch idêntico ao de uma rodada de outra revisão do mesmo repositório é recusado. Um patch parecido abre uma revisão nova (seção 8.4). |
| 91 | De onde vêm as convenções de uma revisão de `.patch`? | Do último commit da branch padrão do repositório, seja qual for a branch em checkout (seção 8.4). |
| 92 | Como se calcula a rodada seguinte de um `.patch`? | Pela diferença entre os dois patches, supondo que partem do mesmo código: por isso o novo traz a mudança inteira, e não só as correções. Um patch que muda o mesmo que o anterior é recusado (seção 11). |
| 93 | O que fazer com os grupos independentes pequenos? | Juntar os vizinhos numa parte só, até o limite do repositório, com os blocos e os imports junto dos símbolos do mesmo arquivo. Uma rodada real de 42 passos tinha 21 grupos, 17 deles com um passo só: uma parte por grupo não ajudaria (seção 12.2). |
| 94 | Quando a IA dá títulos às partes? | Quando o revisor aceita a divisão. A proposta mostra passos, minutos e arquivos sem usar a IA, e recusar não gasta nada. As partes valem na hora, com um nome provisório, e os títulos chegam em seguida (seções 10.2 e 12.2). |
| 95 | Dá para mudar de ideia sobre a divisão? | Sim, enquanto a rodada está em revisão. Quem recusa ainda tem "Dividir em partes" no roteiro, e quem aceita tem "Voltar ao roteiro único". As decisões já tomadas ficam; só mudam a ordem e o número dos passos (seção 12.2). |
| 96 | Onde fica o histórico? | Na página de cada repositório, e não num item próprio do menu. Cada revisão se expande ali mesmo, com as rodadas, as decisões contadas, os pedidos e as conversas. O texto completo de uma conversa se lê no passo dela; a conversa sobre a revisão abre ao lado do código, na rodada mais recente (seção 9). |
| 97 | O que a busca do histórico olha? | O texto dos pedidos, as perguntas e as respostas dos chats, o símbolo e o arquivo dos passos em que há pedidos e o nome das revisões (as branches, ou o nome do patch). Procura o trecho como foi digitado, sem diferenciar maiúsculas nem acentos. Os pedidos importados da sessão do agente (a intenção) ficam de fora (seção 9). |
| 98 | Em que passo uma revisão aberta é retomada? | No último passo que o revisor abriu na rodada, mesmo que já decidido; `u` leva ao próximo pendente. Sem nenhum passo aberto, vale o primeiro pendente. Com todos decididos, "Rever o roteiro" abre o primeiro passo. Olhar uma rodada encerrada não muda o lugar guardado (seção 9). |
| 99 | Em que sistemas o painel roda? | Windows (x86_64), macOS (Apple Silicon e Intel) e Linux (x86_64). Cada release traz um pacote por sistema, montado e experimentado no GitHub Actions, sem depender de Rust nem de Node. Os pacotes não têm assinatura digital. O seletor de pastas (decisão 38) usa o diálogo do próprio sistema: PowerShell no Windows, `osascript` no macOS, `zenity` ou `kdialog` no Linux (seção 5). |
| 100 | Como o pacote baixado funciona? | Um programa iniciador cria a pasta de dados do usuário, atualiza o banco e roda o servidor e o worker da fila juntos, até o `Ctrl+C`. Os dados ficam fora da pasta do pacote, então atualizar é só trocar o pacote (seção 5). |
| 101 | O agente vê as configurações do painel? | Não. As variáveis do `.env` do painel saem do ambiente do agente, menos as do próprio Claude Code. Sem isso, os testes que ele roda no repositório revisado usariam o `DATABASE_URL` do painel (seção 10). |
| 102 | O que acontece ao abrir o programa com dois cliques? | O iniciador abre o painel no navegador assim que o servidor responde, a menos que receba `--no-browser` ou que o Linux esteja sem interface gráfica. Se já houver um painel com a mesma pasta de dados, ele abre esse painel, na porta em que estiver, em vez de falhar. Um erro ao iniciar fica na tela: no Windows, a janela espera o Enter; no Linux, que não abre terminal, aparece um diálogo do `zenity` ou do `kdialog` (seção 5). |
| 103 | O painel tem um aplicativo desktop? | Sim, em Tauri, com um instalador por sistema: `.exe` no Windows, `.dmg` no macOS, `.deb` e `.rpm` no Linux. É só uma janela em volta do mesmo painel: ela leva o pacote da decisão 100 dentro de si e o inicia. O pacote que abre no navegador continua existindo, para outras distribuições do Linux e para quem o prefere. O Electron ficou de fora por embutir um Chromium em cada instalador. A janela não dá à página nenhum acesso ao sistema, e os links externos abrem no navegador (seção 5). |
| 104 | O que acontece com a IA quando a janela do aplicativo se fecha? | Ela é encerrada na hora, com o que estiver rodando, e o painel junto, mesmo que a janela trave. O trabalho interrompido aparece como falha, e um lote não é reenviado sozinho: o que o agente já editou fica na pasta dele. No pacote do navegador, o primeiro `Ctrl+C` continua esperando a IA terminar, e o segundo a encerra (seção 5). |
| 105 | Como o aplicativo encontra o Claude Code? | Aberto por um ícone, ele não recebe o `PATH` do terminal. Se o `claude` não estiver no que recebeu, o iniciador pergunta o `PATH` ao shell do usuário e procura também em `~/.local/bin`, `/opt/homebrew/bin` e `/usr/local/bin`. Vale no macOS e no Linux; o Windows não precisa. `CLAUDE_BINARY` continua valendo antes de tudo (seção 5). |
| 106 | O fundo dos modais é de vidro? | Não, é CSS, com a mesma aparência: ele já era quase opaco. O kit desenha todos os vidros num canvas só, do tamanho do maior, e o WebKit (a janela no macOS e no Linux) copia esse canvas inteiro a cada vidro e a cada quadro, o que fazia os modais travarem. Pelo mesmo motivo, a luz dos vidros não segue o cursor, e a barra lateral desliza sem rediagramar a página a cada quadro (seção 15). |
| 107 | Qual é a página inicial? | A dos repositórios. Uma revisão sempre pertence a um repositório, então se chega a ela por ele: a lista com as revisões de todos os repositórios e o item "Revisões" da barra lateral saíram. Os endereços antigos, `/repositories` e `/reviews`, levam à página inicial. "Repositórios" fica marcado na barra lateral também nas páginas de um repositório e de uma revisão, e leva de volta ao início (seção 9). |
| 108 | O que a página inicial mostra de cada repositório? | O que ajuda a escolher por onde continuar: a branch em uso, a última atividade, as revisões abertas e concluídas, os passos decididos, o tempo que falta e a situação das revisões abertas, contando só a rodada mais recente de cada uma. Não lista as revisões, que ficam na página do repositório. Enquanto há uma análise em andamento, a página se atualiza sozinha (seção 9). |
