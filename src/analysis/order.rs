//! Puts the steps of a script in review order: what is used comes before what uses it, symbols that use each other
//! become one step, and tests follow the symbol they test.

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap, HashSet};

use petgraph::algo::tarjan_scc;
use petgraph::graph::{DiGraph, NodeIndex};

use crate::analysis::resolve::{Node, resolve};
use crate::analysis::{Candidate, ChangedSymbol, StepDraft};
use crate::models::{ChangeType, StepKind};

/// Orders the candidates and links them: each step in the result lists the steps before it that it uses, and a
/// test points at the step it tests. Steps without a symbol (blocks and generated files) keep their place in the
/// file order, so only the symbols that have to move do. Each step comes with the symbols it stands for.
pub fn arrange(candidates: Vec<Candidate>) -> Vec<(StepDraft, Vec<ChangedSymbol>)> {
    let (drafts, mut symbols): (Vec<StepDraft>, Vec<Option<ChangedSymbol>>) = candidates
        .into_iter()
        .map(|candidate| (candidate.draft, candidate.symbol))
        .unzip();
    let nodes: Vec<Option<Node>> = symbols
        .iter()
        .map(|symbol| symbol.as_ref().map(|symbol| symbol.node.clone()))
        .collect();

    let uses = resolve(&nodes);
    let is_test: Vec<bool> = nodes
        .iter()
        .map(|node| node.as_ref().is_some_and(|node| node.is_test))
        .collect();

    let slots = components(&uses, &is_test);
    let mut slot_of = vec![0; drafts.len()];

    for (slot, members) in slots.iter().enumerate() {
        for &member in members {
            slot_of[member] = slot;
        }
    }

    let tests: Vec<usize> = (0..drafts.len()).filter(|&index| is_test[index]).collect();
    let anchors = anchors(&tests, &uses, &is_test, &slot_of);
    let sequence = order_tests(&tests, &uses, &is_test, &anchors);

    // The final order: every slot, each followed by the tests that stop at it; tests nobody claims go last...
    let mut after_slot: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut unclaimed = Vec::new();

    for &test in &sequence {
        match anchors.get(&test) {
            Some(&slot) => after_slot.entry(slot).or_default().push(test),
            None => unclaimed.push(test),
        }
    }

    let mut placed: Vec<Placed> = Vec::with_capacity(drafts.len());

    for slot in 0..slots.len() {
        placed.push(Placed::Slot(slot));
        placed.extend(
            after_slot
                .remove(&slot)
                .unwrap_or_default()
                .into_iter()
                .map(Placed::Test),
        );
    }

    placed.extend(unclaimed.into_iter().map(Placed::Test));

    let mut position_of = vec![0; drafts.len()];
    let mut position_of_slot = vec![0; slots.len()];

    for (position, entry) in placed.iter().enumerate() {
        match entry {
            Placed::Slot(slot) => {
                position_of_slot[*slot] = position;

                for &member in &slots[*slot] {
                    position_of[member] = position;
                }
            }
            Placed::Test(test) => position_of[*test] = position,
        }
    }

    let mut drafts: Vec<Option<StepDraft>> = drafts.into_iter().map(Some).collect();

    placed
        .iter()
        .enumerate()
        .map(|(position, entry)| {
            let (members, tests_step) = match entry {
                Placed::Slot(slot) => (slots[*slot].clone(), None),
                Placed::Test(test) => (vec![*test], anchors.get(test).map(|slot| position_of_slot[*slot])),
            };

            let mut depends_on: Vec<usize> = members
                .iter()
                .flat_map(|&member| uses[member].iter().map(|&target| position_of[target]))
                .filter(|&target| target != position)
                .collect();

            depends_on.sort_unstable();
            depends_on.dedup();

            let parts: Vec<StepDraft> = members
                .iter()
                .map(|&member| drafts[member].take().expect("each draft is placed once"))
                .collect();
            let mut draft = if parts.len() == 1 {
                parts.into_iter().next().expect("one part")
            } else {
                cycle_group(parts)
            };

            draft.depends_on = depends_on;
            draft.tests = tests_step;

            let members = members.iter().filter_map(|&member| symbols[member].take()).collect();

            (draft, members)
        })
        .collect()
}

enum Placed {
    /// A step of the script that is not a test: one symbol, or the symbols of a cycle.
    Slot(usize),
    Test(usize),
}

/// The groups of drafts that are not tests, in the order they are reviewed: the ones in a cycle together, the
/// ones that are used before the ones that use them, and the file order wherever the graph does not decide.
fn components(uses: &[Vec<usize>], is_test: &[bool]) -> Vec<Vec<usize>> {
    let mut graph: DiGraph<usize, ()> = DiGraph::new();
    let mut vertex: HashMap<usize, NodeIndex> = HashMap::new();

    for index in (0..uses.len()).filter(|&index| !is_test[index]) {
        vertex.insert(index, graph.add_node(index));
    }

    // An edge goes from what is used to what uses it...
    for (&index, &user) in &vertex {
        for &used in uses[index].iter().filter(|&&used| !is_test[used]) {
            graph.add_edge(vertex[&used], user, ());
        }
    }

    let mut components: Vec<Vec<usize>> = tarjan_scc(&graph)
        .into_iter()
        .map(|component| {
            let mut members: Vec<usize> = component.into_iter().map(|vertex| graph[vertex]).collect();
            members.sort_unstable();

            members
        })
        .collect();

    // A stable starting point, so the result does not depend on how the library walks the graph...
    components.sort_by_key(|members| members[0]);

    let mut component_of = HashMap::new();

    for (component, members) in components.iter().enumerate() {
        for &member in members {
            component_of.insert(member, component);
        }
    }

    let mut waiting = vec![0usize; components.len()];
    let mut next: Vec<HashSet<usize>> = vec![HashSet::new(); components.len()];

    for (component, members) in components.iter().enumerate() {
        for &member in members {
            for &used in uses[member].iter().filter(|&&used| !is_test[used]) {
                let used = component_of[&used];

                if used != component && next[used].insert(component) {
                    waiting[component] += 1;
                }
            }
        }
    }

    let mut ready: BinaryHeap<Reverse<(usize, usize)>> = (0..components.len())
        .filter(|&component| waiting[component] == 0)
        .map(|component| Reverse((components[component][0], component)))
        .collect();
    let mut ordered = Vec::with_capacity(components.len());

    while let Some(Reverse((_, component))) = ready.pop() {
        ordered.push(components[component].clone());

        for &user in &next[component] {
            waiting[user] -= 1;

            if waiting[user] == 0 {
                ready.push(Reverse((components[user][0], user)));
            }
        }
    }

    ordered
}

/// The slot each test stops at: right after the last of the symbols it uses, directly or through the helpers of
/// the test code. A helper nobody tests with stops where its first user does.
fn anchors(tests: &[usize], uses: &[Vec<usize>], is_test: &[bool], slot_of: &[usize]) -> HashMap<usize, usize> {
    let mut anchors: HashMap<usize, usize> = HashMap::new();

    for &test in tests {
        let mut seen = HashSet::from([test]);
        let mut pending = vec![test];

        while let Some(current) = pending.pop() {
            for &used in &uses[current] {
                if !is_test[used] {
                    let slot = slot_of[used];
                    let anchor = anchors.entry(test).or_insert(slot);
                    *anchor = (*anchor).max(slot);
                } else if seen.insert(used) {
                    pending.push(used);
                }
            }
        }
    }

    // A helper that tests no symbol stops where its earliest user does...
    let mut inherited: HashSet<usize> = HashSet::new();

    loop {
        let mut changed = false;

        for &test in tests {
            let Some(&anchor) = anchors.get(&test) else {
                continue;
            };

            for &helper in uses[test].iter().filter(|&&used| is_test[used]) {
                let current = anchors.get(&helper).copied();
                let unclaimed = current.is_none() || (inherited.contains(&helper) && current > Some(anchor));

                if unclaimed {
                    anchors.insert(helper, anchor);
                    inherited.insert(helper);
                    changed = true;
                }
            }
        }

        if !changed {
            break;
        }
    }

    anchors
}

/// The tests in the order they appear: by the slot they stop at, then by file order, but never before the test
/// helpers they use.
fn order_tests(tests: &[usize], uses: &[Vec<usize>], is_test: &[bool], anchors: &HashMap<usize, usize>) -> Vec<usize> {
    let key = |test: usize| (anchors.get(&test).copied().unwrap_or(usize::MAX), test);
    let mut remaining: BTreeSet<(usize, usize)> = tests.iter().map(|&test| key(test)).collect();
    let mut done: HashSet<usize> = HashSet::new();
    let mut sequence = Vec::with_capacity(tests.len());

    while let Some(&first) = remaining.first() {
        let ready = remaining.iter().copied().find(|&(_, test)| {
            uses[test]
                .iter()
                .all(|&used| !is_test[used] || used == test || done.contains(&used))
        });
        // A cycle among helpers has no right order, so the earliest one goes first...
        let (_, test) = ready.unwrap_or(first);

        remaining.remove(&key(test));
        done.insert(test);
        sequence.push(test);
    }

    sequence
}

/// One step for symbols that use each other, with all their diffs, grouped by file.
fn cycle_group(members: Vec<StepDraft>) -> StepDraft {
    let first = &members[0];
    let mut files: Vec<&str> = Vec::new();

    for member in &members {
        if !files.contains(&member.file_path.as_str()) {
            files.push(&member.file_path);
        }
    }

    let diff = files
        .iter()
        .map(|file| {
            let hunks: String = members
                .iter()
                .filter(|member| member.file_path == *file)
                .map(|member| member.diff.as_str())
                .collect();

            format!("diff --git a/{file} b/{file}\n{hunks}")
        })
        .collect();
    let change_type = if members.iter().all(|member| member.change_type == first.change_type) {
        first.change_type
    } else {
        ChangeType::Modified
    };

    StepDraft {
        kind: StepKind::CycleGroup,
        language: first.language,
        file_path: first.file_path.clone(),
        symbol_name: Some(
            members
                .iter()
                .filter_map(|member| member.symbol_name.as_deref())
                .collect::<Vec<_>>()
                .join(", "),
        ),
        symbol_kind: None,
        change_type,
        diff,
        lines_changed: members.iter().map(|member| member.lines_changed).sum(),
        depends_on: Vec::new(),
        tests: None,
        previous_file_path: None,
        previous_symbol_name: None,
        callers: Vec::new(),
        callees: Vec::new(),
    }
}
