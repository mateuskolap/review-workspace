use std::fmt::Write;

use crate::batch::Destination;
use crate::git::diff::FileDiff;
use crate::models::{RequestKind, ReviewRound, Step};
use crate::requests::Asked;

/// How many files a list names before it only counts the rest.
const LISTED_FILES: usize = 20;

/// The round's requests, numbered, and how to work on them. It goes on with the session that wrote the code, so it says
/// where each request is, and not what the code is.
/// Without a destination, the change is a patch, and so is what the next round starts from.
pub fn batch(round: &ReviewRound, requests: &[Asked], destination: Option<&Destination>) -> String {
    let (own, unmet): (Vec<_>, Vec<_>) = requests.iter().partition(|asked| asked.round.id == round.id);
    let (changes, reverts): (Vec<_>, Vec<_>) = own
        .into_iter()
        .partition(|asked| asked.request.kind == RequestKind::Change);

    let place_of_work = destination
        .map(|destination| format!(" na branch `{}`", destination.branch))
        .unwrap_or_default();
    let mut text = format!(
        "A revisão do que você fez{place_of_work} terminou, e a pessoa que revisou pediu as correções abaixo. Aplique \
         todas.\n\n"
    );

    if let Some(destination) = destination
        && let Some(folder) = &destination.folder
    {
        let _ = writeln!(
            text,
            "- Pasta de trabalho: {}, na branch `{}`",
            folder.display(),
            destination.branch
        );
    }

    if let Some(head_ref) = &round.head_ref {
        let _ = writeln!(text, "- Código revisado: até o commit {}", short(head_ref));
    } else {
        text.push_str(
            "- Código revisado: um patch com a sua mudança. As linhas citadas são as dos arquivos com ele aplicado.\n",
        );
    }

    let mut number = 0;

    if !unmet.is_empty() {
        let _ = writeln!(
            text,
            "\n## Pedidos de antes, ainda não atendidos\n\n\
             Já foram pedidos numa rodada anterior, e o que você fez depois não resolveu. As linhas são as do {} em cada \
             um.",
            if destination.is_some() {
                "commit citado"
            } else {
                "patch da rodada citada"
            }
        );

        for asked in unmet {
            number += 1;
            let _ = write!(text, "\n{number}. {}", place(&asked.step));

            if let Some(head_ref) = &asked.round.head_ref {
                let _ = write!(text, ", no commit {}", short(head_ref));
            } else {
                let _ = write!(text, ", na rodada {}", asked.round.number);
            }

            text.push('\n');

            if asked.request.kind == RequestKind::Revert {
                text.push_str("   Desfaça a mudança");

                if let Some(base_ref) = &asked.round.base_ref {
                    let _ = write!(text, ", deixando o código como era no commit {}", short(base_ref));
                }

                text.push_str(".\n");
            }

            text.push_str(&indented(asked.request.body.as_deref().unwrap_or_default()));

            // A note that says it was met is one the reviewer disagreed with...
            if let Some(evaluation) = asked
                .request
                .evaluation
                .as_ref()
                .filter(|evaluation| !evaluation.addressed)
            {
                text.push_str(&indented(&format!("O que falta: {}", evaluation.note)));
            }
        }
    }

    if !changes.is_empty() {
        text.push_str("\n## Alterações pedidas\n");

        for asked in changes {
            number += 1;
            let _ = write!(text, "\n{number}. {}\n", place(&asked.step));
            text.push_str(&indented(asked.request.body.as_deref().unwrap_or_default()));
        }
    }

    if !reverts.is_empty() {
        text.push_str("\n## Reversões pedidas\n\nDesfaça a mudança de cada item");

        if let Some(base_ref) = &round.base_ref {
            let _ = write!(text, ", deixando o código como era no commit {}", short(base_ref));
        }

        text.push_str(", e ajuste o que dependia dela.\n");

        for asked in reverts {
            number += 1;
            let _ = write!(text, "\n{number}. {}\n", place(&asked.step));
            text.push_str(&indented(asked.request.body.as_deref().unwrap_or_default()));
        }
    }

    text.push_str(
        "\n## Como trabalhar\n\n\
         - Faça só o que foi pedido, seguindo as instruções e as skills deste repositório. Se um pedido não puder ser \
         atendido, não force: explique o motivo no fim.\n",
    );

    match destination {
        Some(destination) => {
            let _ = writeln!(
                text,
                "- Commite as correções na branch `{}`, seguindo as convenções de commit do repositório (por exemplo, a \
                 skill `commit-conventions`, se existir), e não deixe nada seu sem commit. Não reescreva os commits que \
                 já existem e não faça push: a próxima rodada da revisão parte deles.",
                destination.branch
            );

            if !destination.uncommitted_files.is_empty() {
                let _ = writeln!(
                    text,
                    "- Estes arquivos já tinham alterações sem commit antes deste lote, que não são suas. Não as inclua \
                     nos commits nem as desfaça: {}.",
                    listed(&destination.uncommitted_files)
                );
            }
        }
        None => text.push_str(
            "- A próxima rodada da revisão parte de um novo patch, com a mudança inteira já corrigida, e não só com as \
             correções. Faça-o a partir do mesmo código de que o anterior partiu. Não faça push.\n",
        ),
    }

    text.push_str("- No fim, diga em poucas linhas o que fez em cada pedido, pelo número.\n");

    text
}

/// Asks for a commit of what the batch left behind.
pub fn commit(destination: &Destination, uncommitted_before: &[String]) -> String {
    let mut text = format!(
        "Ficaram alterações sem commit na branch `{}`, e só o que está commitado entra na próxima rodada da revisão: \
         {}.\n\n\
         Commite as que você fez, seguindo as convenções de commit do repositório. Não mude o código, não reescreva os \
         commits que já existem e não faça push. Se algo não deve ser commitado, deixe como está e diga por quê.\n",
        destination.branch,
        listed(&destination.uncommitted_files)
    );

    if !uncommitted_before.is_empty() {
        let _ = write!(
            text,
            "\nEstes já tinham alterações sem commit antes do lote, que não são suas: {}.\n",
            listed(uncommitted_before)
        );
    }

    text
}

/// The step's symbol and where its changed lines are, as in "`Cart::total`, em src/cart.rs, linhas 10 a 14".
pub fn place(step: &Step) -> String {
    let files: Vec<String> = step
        .file_diffs()
        .iter()
        .map(|file| format!("{}{}", file.path, lines(file)))
        .collect();
    let files = if files.is_empty() {
        step.file_path.clone()
    } else {
        files.join("; ")
    };

    let mut place = match &step.symbol_name {
        Some(name) => format!("`{name}`, em {files}"),
        None => files,
    };

    match (&step.previous_symbol_name, &step.previous_file_path) {
        (None, None) => {}
        (Some(name), None) => {
            let _ = write!(place, " (antes, `{name}`)");
        }
        (None, Some(path)) => {
            let _ = write!(place, " (antes, em {path})");
        }
        (Some(name), Some(path)) => {
            let _ = write!(place, " (antes, `{name}`, em {path})");
        }
    }

    place
}

/// The stretch of the new file the change is in, or of the old one when it only removes lines.
fn lines(file: &FileDiff) -> String {
    let changed = || {
        file.hunks
            .iter()
            .flat_map(|hunk| &hunk.lines)
            .filter(|line| line.old_number.is_none() || line.new_number.is_none())
    };
    let stretch = |numbers: Vec<u32>| Some((*numbers.iter().min()?, *numbers.iter().max()?));

    let (first, last, note) =
        if let Some((first, last)) = stretch(changed().filter_map(|line| line.new_number).collect()) {
            (first, last, "")
        } else if let Some((first, last)) = stretch(changed().filter_map(|line| line.old_number).collect()) {
            (first, last, " da versão anterior")
        } else {
            return String::new();
        };

    if first == last {
        format!(", linha {first}{note}")
    } else {
        format!(", linhas {first} a {last}{note}")
    }
}

/// The reviewer's text under its number in the list.
fn indented(body: &str) -> String {
    body.lines()
        .map(|line| {
            if line.trim().is_empty() {
                "\n".to_owned()
            } else {
                format!("   {line}\n")
            }
        })
        .collect()
}

fn listed(files: &[String]) -> String {
    let named = files
        .iter()
        .take(LISTED_FILES)
        .map(|file| format!("`{file}`"))
        .collect::<Vec<_>>()
        .join(", ");

    match files.len().saturating_sub(LISTED_FILES) {
        0 => named,
        rest => format!("{named} e mais {rest}"),
    }
}

fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}
