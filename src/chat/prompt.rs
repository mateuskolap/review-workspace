use std::fmt::Write;

use crate::explanations::change_label;
use crate::models::{ConventionFinding, Message, MessageRole, Repository, Review, ReviewRound, Source, Step};
use crate::sessions::TALKING;

/// The message that opens the conversation about a step: `description` is the same the explanation gets.
pub fn about_step(step: &Step, head_ref: &str, description: &str, findings: &[ConventionFinding]) -> String {
    let mut prompt = format!(
        "{TALKING} A revisão \
         segue um roteiro: um passo por símbolo alterado, em ordem de dependência. A conversa é sobre o passo \
         abaixo.\n\n{description}"
    );

    if let Some(explanation) = &step.explanation {
        let _ = writeln!(
            prompt,
            "\n## A explicação que a pessoa já leu\n\n{}",
            explanation.summary
        );

        for change in &explanation.changes {
            let _ = writeln!(
                prompt,
                "- {}, a partir da linha {}: {}",
                change.file_path, change.start, change.explanation
            );
        }

        for impact in &explanation.impacts {
            let _ = writeln!(prompt, "- Impacto: {impact}");
        }

        for finding in findings {
            let _ = writeln!(
                prompt,
                "- Convenção descumprida ({}): {} {}",
                finding.skill_path, finding.rule, finding.message
            );
        }
    }

    prompt.push_str(&rules(head_ref));
    prompt.push_str(
        "- Os identificadores dos trechos do diff (I1, D1...) não aparecem para a pessoa: cite o arquivo e as \
         linhas.\n",
    );

    prompt
}

/// The message that opens the conversation about the whole review: the script goes whole, and the code is a command
/// away, since a large diff would cost a lot in a conversation that may not need it.
pub fn about_review(
    review: &Review,
    repository: &Repository,
    round: &ReviewRound,
    steps: &[Step],
    base_ref: &str,
    head_ref: &str,
) -> String {
    let Source::Branches { base, head } = &review.source;
    let mut prompt = format!(
        "{TALKING} A conversa \
         é sobre a revisão inteira.\n\n\
         ## A revisão\n\n\
         - Repositório: {}\n\
         - Mudança: a branch `{head}` contra a `{base}`\n\
         - Rodada: {}\n\
         - Commits: de {base_ref} até {head_ref}\n\n\
         ## O roteiro\n\n\
         A mudança foi dividida em passos, um por símbolo alterado, em ordem de dependência. A pessoa conhece os \
         passos pelo número.\n\n",
        repository.name, round.number
    );

    if round.number > 1 {
        prompt.push_str(
            "Esta rodada traz só o que o agente mudou depois da anterior, para atender aos pedidos da pessoa. Os \
             passos têm uma numeração nova.\n\n",
        );
    }

    for step in steps {
        let _ = write!(
            prompt,
            "{}. `{}` em {} ({}, linhas alteradas: {})",
            step.position,
            step.symbol_name.as_deref().unwrap_or("bloco"),
            step.file_path,
            change_label(step.change_type),
            step.lines_changed
        );

        if let Some(explanation) = &step.explanation {
            let _ = write!(prompt, ": {}", explanation.summary);
        }

        prompt.push('\n');
    }

    let _ = write!(
        prompt,
        "\n## O código\n\n\
         O diff não está aqui. Leia o que precisar para responder:\n\n\
         - a mudança inteira: `git diff {base_ref} {head_ref}`\n\
         - um arquivo da mudança: `git diff {base_ref} {head_ref} -- <caminho>`\n\
         - um arquivo como ficou: `git show {head_ref}:<caminho>`\n"
    );
    prompt.push_str(&rules(head_ref));

    prompt
}

fn rules(head_ref: &str) -> String {
    format!(
        "\n## Como conversar\n\n\
         - Não altere nada: nem arquivos, nem o git (commit, checkout, stash...), nem por comandos de shell. O código \
         não pode mudar durante a revisão. Se a pessoa pedir uma correção, diga o que você mudaria e que ela pode \
         registrar isso com \"Pedir alteração\" no passo; os pedidos vão juntos para o agente no fim da rodada.\n\
         - Você pode ler arquivos e rodar comandos, como os testes. A pasta de trabalho é o repositório revisado, mas \
         pode estar em outro commit; o código revisado é o do commit {head_ref}, e um arquivo nessa versão se lê com \
         `git show {head_ref}:<caminho>`. Se rodar testes com a pasta em outro commit, avise.\n\
         - Responda em português do Brasil, direto ao ponto e no tamanho que a pergunta pede.\n\
         - Use Markdown simples (parágrafos, listas, crases e blocos de código), sem títulos nem tabelas: a resposta \
         aparece numa coluna estreita.\n"
    )
}

/// What came before in a conversation whose session the agent no longer has.
pub fn history(messages: &[Message]) -> String {
    let mut history = String::new();

    if messages.is_empty() {
        return history;
    }

    history.push_str("\n## A conversa até aqui\n");

    for message in messages {
        let speaker = match message.role {
            MessageRole::User => "Pessoa",
            MessageRole::Assistant => "Você",
        };
        let _ = write!(history, "\n{speaker}:\n{}\n", message.content);
    }

    history
}

pub fn question(content: &str) -> String {
    format!("\n## A pergunta\n\n{content}\n")
}

/// A question that goes on with a session. The rule that matters most goes along, as a long conversation may bury it.
pub fn follow_up(content: &str) -> String {
    format!(
        "{content}\n\n(Lembrete do painel, não da pessoa: não altere arquivos nem o repositório, nem por comandos de \
         shell.)\n"
    )
}
