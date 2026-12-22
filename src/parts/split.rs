//! Divides a script into parts by its dependency graph alone.

use std::collections::{BTreeMap, HashMap};
use std::ops::Add;

use crate::models::{RepositorySettings, Step};

/// The steps of each part, as places in `steps`, which come in script order. A part never uses anything of a later one.
///
/// Steps that depend on each other, directly or not, form a group, with the blocks around them in their files. A group
/// goes whole in a part unless it alone is over the limits, and then it is cut along the script, whose order is the one
/// of the graph. Small groups next to each other share a part.
pub fn split(steps: &[Step], dependencies: &HashMap<u64, Vec<u64>>, limits: &RepositorySettings) -> Vec<Vec<usize>> {
    let pieces = groups(steps, dependencies)
        .into_iter()
        .flat_map(|group| pack(with_tests(steps, group), steps, limits))
        .collect();

    pack(pieces, steps, limits)
}

/// The groups of steps that don't depend on each other, by their first step.
fn groups(steps: &[Step], dependencies: &HashMap<u64, Vec<u64>>) -> Vec<Vec<usize>> {
    let place: HashMap<u64, usize> = steps.iter().enumerate().map(|(index, step)| (step.id, index)).collect();
    let mut groups = Groups::of(steps.len());

    for (index, step) in steps.iter().enumerate() {
        let used = dependencies.get(&step.id).into_iter().flatten();

        for used in used.chain(&step.tests_step_id).filter_map(|id| place.get(id)) {
            groups.join(index, *used);
        }
    }

    // A block, such as the imports, goes with a symbol of its file, but never joins two groups that share the file...
    for (index, step) in steps.iter().enumerate().filter(|(_, step)| step.symbol_name.is_none()) {
        let is_neighbor = |&other: &usize| steps[other].file_path == step.file_path;
        let has_symbol = |other: &usize| steps[*other].symbol_name.is_some();
        let neighbor = (index + 1..steps.len())
            .chain((0..index).rev())
            .filter(is_neighbor)
            .find(has_symbol)
            .or_else(|| (0..index).find(is_neighbor));

        if let Some(neighbor) = neighbor {
            groups.join(index, neighbor);
        }
    }

    let mut members: BTreeMap<usize, Vec<usize>> = BTreeMap::new();

    for index in 0..steps.len() {
        members.entry(groups.first_of(index)).or_default().push(index);
    }

    members.into_values().collect()
}

/// Which steps are in the same group, each group known by its first step.
struct Groups(Vec<usize>);

impl Groups {
    fn of(count: usize) -> Self {
        Self((0..count).collect())
    }

    fn first_of(&self, mut index: usize) -> usize {
        while self.0[index] != index {
            index = self.0[index];
        }

        index
    }

    fn join(&mut self, one: usize, other: usize) {
        let (one, other) = (self.first_of(one), self.first_of(other));

        self.0[one.max(other)] = one.min(other);
    }
}

/// The group in pieces that can't be cut: each step with the tests that come right after it.
fn with_tests(steps: &[Step], group: Vec<usize>) -> Vec<Vec<usize>> {
    let mut pieces: Vec<Vec<usize>> = Vec::new();

    for index in group {
        match pieces.last_mut() {
            Some(piece) if steps[index].tests_step_id == Some(steps[piece[0]].id) => piece.push(index),
            _ => pieces.push(vec![index]),
        }
    }

    pieces
}

/// Joins pieces next to each other for as long as they fit in the limits, aiming at parts of about the same size. A piece
/// that doesn't fit by itself stays alone.
fn pack(pieces: Vec<Vec<usize>>, steps: &[Step], limits: &RepositorySettings) -> Vec<Vec<usize>> {
    let size_of = |piece: &[usize]| {
        piece
            .iter()
            .map(|&index| Size::of(&steps[index]))
            .fold(Size::default(), Add::add)
    };
    let total = pieces
        .iter()
        .map(|piece| size_of(piece))
        .fold(Size::default(), Add::add)
        .share_of(limits);
    let target = total / total.ceil().max(1.0);

    let mut parts: Vec<Vec<usize>> = Vec::new();
    let mut current = Size::default();

    for piece in pieces {
        let next = current + size_of(&piece);
        let fits = next.share_of(limits) <= 1.0
            // Past the middle of the way to the target, stopping before the piece leaves the part closer to it...
            && next.share_of(limits) - target <= target - current.share_of(limits);

        match parts.last_mut() {
            Some(part) if fits || next == current => {
                part.extend(piece);
                current = next;
            }
            _ => {
                current = size_of(&piece);
                parts.push(piece);
            }
        }
    }

    // What is left at the end may be too little to stand as a part...
    if let [.., before, last] = parts.as_slice()
        && size_of(last).share_of(limits) < target / 2.0
        && (size_of(before) + size_of(last)).share_of(limits) <= 1.0
        && let Some(last) = parts.pop()
        && let Some(before) = parts.last_mut()
    {
        before.extend(last);
    }

    parts
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Size {
    steps: u32,
    seconds: u32,
}

impl Size {
    fn of(step: &Step) -> Self {
        Self {
            steps: u32::from(step.kind.is_reviewable()),
            seconds: step.estimated_seconds.unwrap_or(0),
        }
    }

    /// How much of the limits it takes, by the one it is closer to: 1 is as large as a part may be.
    fn share_of(self, limits: &RepositorySettings) -> f64 {
        let steps = f64::from(self.steps) / f64::from(limits.max_steps.max(1));
        let time = f64::from(self.seconds) / f64::from(limits.max_minutes.max(1) * 60);

        steps.max(time)
    }
}

impl Add for Size {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            steps: self.steps + other.steps,
            seconds: self.seconds + other.seconds,
        }
    }
}
