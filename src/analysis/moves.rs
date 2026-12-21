//! Finds the symbols that left one place and arrived at another: a function moved to another file, a method moved
//! to another type, or a symbol renamed. The diff shows each of them as one removal and one addition.

use std::collections::{HashMap, HashSet};

use similar::{Algorithm, DiffTag, capture_diff_slices, diff_ratio, group_diff_ops};

use crate::analysis::{Candidate, Code, StepDraft, push_line, range};
use crate::git::diff::LineKind;
use crate::models::{ChangeType, StepKind, SymbolKind};

/// How much of its code a symbol that changed place must keep to count as the same symbol.
const KEPT_TO_MOVE: f32 = 0.5;

/// Joins each removed symbol with the added one it became. Without a change to its code, the pair becomes one
/// collapsed step that says where it went. With changes, the pair is moved only when both have the same name and
/// no other symbol could be the match; it then becomes one step with the diff from its old code to the new.
pub fn pair(candidates: Vec<Candidate>) -> Vec<Candidate> {
    let removed = indices(&candidates, ChangeType::Deleted);
    let added = indices(&candidates, ChangeType::Added);

    let unchanged = one_to_one(&removed, &added, |index| {
        (identity(&candidates[index]), same_code_key(&candidates[index]))
    });

    let paired: HashSet<usize> = unchanged.iter().flat_map(|&(from, to)| [from, to]).collect();
    let left =
        |side: &[usize]| -> Vec<usize> { side.iter().copied().filter(|index| !paired.contains(index)).collect() };
    let changed: Vec<(usize, usize)> = one_to_one(&left(&removed), &left(&added), |index| {
        (identity(&candidates[index]), name(&candidates[index]).to_owned())
    })
    .into_iter()
    .filter(|&(from, to)| keeps_enough(&candidates[from], &candidates[to]))
    .collect();

    let mut candidates: Vec<Option<Candidate>> = candidates.into_iter().map(Some).collect();

    // The pair takes the place of the symbol where it arrived...
    for (from, to) in unchanged {
        let from = candidates[from].take().expect("a removed symbol");

        moved(from, candidates[to].as_mut().expect("an added symbol"));
    }

    for (from, to) in changed {
        let from = candidates[from].take().expect("a removed symbol");

        moved_with_changes(from, candidates[to].as_mut().expect("an added symbol"));
    }

    candidates.into_iter().flatten().collect()
}

/// The candidates that stand for a whole symbol that came or went.
fn indices(candidates: &[Candidate], change_type: ChangeType) -> Vec<usize> {
    candidates
        .iter()
        .enumerate()
        .filter_map(|(index, candidate)| {
            (candidate.draft.kind == StepKind::Symbol
                && candidate.draft.change_type == change_type
                && candidate.symbol.is_some())
            .then_some(index)
        })
        .collect()
}

/// The pairs of a removed and an added symbol that share a key no other symbol on either side has.
fn one_to_one<K: Eq + std::hash::Hash>(
    removed: &[usize],
    added: &[usize],
    key: impl Fn(usize) -> K,
) -> Vec<(usize, usize)> {
    let mut sides: HashMap<K, (Vec<usize>, Vec<usize>)> = HashMap::new();

    for &index in removed {
        sides.entry(key(index)).or_default().0.push(index);
    }

    for &index in added {
        sides.entry(key(index)).or_default().1.push(index);
    }

    let mut pairs: Vec<(usize, usize)> = sides
        .into_values()
        .filter_map(|(from, to)| match (from.as_slice(), to.as_slice()) {
            ([from], [to]) => Some((*from, *to)),
            _ => None,
        })
        .collect();

    pairs.sort_unstable();

    pairs
}

/// What a symbol must share with another to be the same one: its language and its kind.
fn identity(candidate: &Candidate) -> (Option<&'static str>, Option<SymbolKind>) {
    (candidate.draft.language, candidate.draft.symbol_kind)
}

/// The symbol's own name, the last segment of its path (`total` for `Cart::total`).
fn name(candidate: &Candidate) -> &str {
    candidate
        .symbol
        .as_ref()
        .and_then(|symbol| symbol.node.path.last())
        .map_or("", String::as_str)
}

/// Whether a symbol that arrived kept enough of the code of the one that left to be the same symbol.
fn keeps_enough(from: &Candidate, to: &Candidate) -> bool {
    let code = |candidate: &Candidate, after: bool| {
        let symbol = candidate.symbol.as_ref()?;

        if after {
            symbol.after.clone()
        } else {
            symbol.before.clone()
        }
    };

    let (Some(old), Some(new)) = (code(from, false), code(to, true)) else {
        return false;
    };

    similarity(&old.lines, &new.lines) >= KEPT_TO_MOVE
}

/// The symbol's code without what does not change its meaning: the indentation, the spacing and the blank lines,
/// with its own name blanked out so a renamed symbol still matches.
fn same_code_key(candidate: &Candidate) -> String {
    let symbol = candidate.symbol.as_ref().expect("a symbol");
    let Some(code) = symbol.before.as_ref().or(symbol.after.as_ref()) else {
        return String::new();
    };
    let name = name(candidate);

    code.lines
        .iter()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .map(|line| blank_out(&line, name))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The text with each whole-word use of `name` replaced by a placeholder.
fn blank_out(text: &str, name: &str) -> String {
    if name.is_empty() {
        return text.to_owned();
    }

    let is_word = |character: Option<char>| {
        character.is_some_and(|character| character.is_alphanumeric() || "_$".contains(character))
    };
    let mut result = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(at) = rest.find(name) {
        let (before, after) = (&rest[..at], &rest[at + name.len()..]);
        let whole = !is_word(before.chars().last().or_else(|| result.chars().last())) && !is_word(after.chars().next());

        result.push_str(before);
        result.push_str(if whole { "\u{0}" } else { name });
        rest = after;
    }

    result.push_str(rest);

    result
}

fn similarity(old: &[String], new: &[String]) -> f32 {
    let ops = capture_diff_slices(Algorithm::Histogram, old, new);

    diff_ratio(&ops, old.len(), new.len())
}

/// The added symbol becomes the collapsed step of a symbol that changed place or name and nothing else.
fn moved(from: Candidate, to: &mut Candidate) {
    let renamed = name(&from) != name(to);
    let draft = &mut to.draft;

    remember_origin(draft, &from.draft);
    draft.kind = StepKind::Moved;
    draft.change_type = if renamed {
        ChangeType::Renamed
    } else {
        ChangeType::Moved
    };
    draft.lines_changed += from.draft.lines_changed;
    draft.diff = by_file(&[&from.draft, draft]);
}

/// The added symbol becomes an ordinary step whose diff goes from the old code to the new.
fn moved_with_changes(from: Candidate, to: &mut Candidate) {
    let (Some(old), Some(new)) = (
        from.symbol.as_ref().and_then(|symbol| symbol.before.as_ref()),
        to.symbol.as_ref().and_then(|symbol| symbol.after.as_ref()),
    ) else {
        return;
    };

    let (diff, lines_changed) = compare(old, new);
    let draft = &mut to.draft;

    remember_origin(draft, &from.draft);
    draft.change_type = ChangeType::Modified;
    draft.lines_changed = lines_changed;
    draft.diff = diff;
}

fn remember_origin(draft: &mut StepDraft, from: &StepDraft) {
    draft.previous_file_path = (from.file_path != draft.file_path).then(|| from.file_path.clone());
    draft.previous_symbol_name = (from.symbol_name != draft.symbol_name)
        .then(|| from.symbol_name.clone())
        .flatten();
}

/// The diffs of the steps, each under the file it comes from, in the order the files first appear.
fn by_file(drafts: &[&StepDraft]) -> String {
    let mut files: Vec<&str> = Vec::new();

    for draft in drafts {
        if !files.contains(&draft.file_path.as_str()) {
            files.push(&draft.file_path);
        }
    }

    files
        .iter()
        .map(|file| {
            let hunks: String = drafts
                .iter()
                .filter(|draft| draft.file_path == *file)
                .map(|draft| draft.diff.as_str())
                .collect();

            format!("diff --git a/{file} b/{file}\n{hunks}")
        })
        .collect()
}

/// A unified diff from one version of a symbol's code to the other, numbered by the lines of each file, and how
/// many lines it adds and removes.
fn compare(old: &Code, new: &Code) -> (String, u32) {
    let ops = capture_diff_slices(Algorithm::Histogram, &old.lines, &new.lines);
    let mut text = String::new();
    let mut changed = 0;

    for group in group_diff_ops(ops, 3) {
        let (Some(first), Some(last)) = (group.first(), group.last()) else {
            continue;
        };
        let (olds, news) = (
            first.old_range().start..last.old_range().end,
            first.new_range().start..last.new_range().end,
        );
        let start = |first_line: u32, lines: &std::ops::Range<usize>| {
            (!lines.is_empty()).then_some(first_line + lines.start as u32)
        };

        text.push_str(&format!(
            "@@ -{} +{} @@\n",
            range(
                start(old.first_line, &olds),
                olds.len() as u32,
                old.first_line - 1 + olds.start as u32
            ),
            range(
                start(new.first_line, &news),
                news.len() as u32,
                new.first_line - 1 + news.start as u32
            ),
        ));

        for op in &group {
            let (tag, olds, news) = op.as_tag_tuple();

            if tag == DiffTag::Equal {
                for line in &old.lines[olds] {
                    push_line(&mut text, LineKind::Context, line);
                }

                continue;
            }

            for line in &old.lines[olds.clone()] {
                push_line(&mut text, LineKind::Removed, line);
            }

            for line in &new.lines[news.clone()] {
                push_line(&mut text, LineKind::Added, line);
            }

            changed += (olds.len() + news.len()) as u32;
        }
    }

    (text, changed)
}
