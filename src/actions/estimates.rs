//! How long a round should take to review: a fixed time per step and per changed line, adjusted to how long the reviewer
//! really takes.

use std::collections::HashMap;
use std::hash::Hash;

use laravel::db::{self, col};

use crate::models::{Decision, StepKind};

const SECONDS_PER_STEP: u32 = 40;
const SECONDS_PER_LINE: u32 = 2;

/// The lines past these are skimmed, as in a long document or a fixture.
const MAX_LINES: u32 = 600;

/// More than this on a step says that the page was left open, and not that the step was hard.
const MAX_SECONDS: u32 = 30 * 60;

/// How many steps tell the reviewer's pace; with fewer, one odd step would weigh too much.
const ENOUGH_STEPS: u32 = 5;

/// How many of the last steps count, so the estimate follows the reviewer as they get faster or slower.
const LAST_STEPS: u64 = 1000;

/// How the reviewer's time compares to the fixed one, by what the steps are.
#[derive(Debug, Default)]
pub struct Pace {
    by_language: HashMap<(StepKind, Option<String>), Sample>,
    by_kind: HashMap<StepKind, Sample>,
    overall: Sample,
}

#[derive(Clone, Copy, Debug, Default)]
struct Sample {
    steps: u32,
    /// The time the reviewer took, and the fixed one for the same steps, in seconds.
    spent: u32,
    fixed: u32,
}

/// A step the reviewer decided on.
#[derive(db::FromRow)]
struct Reviewed {
    kind: StepKind,
    language: Option<String>,
    lines_changed: u32,
    time_spent_seconds: u32,
}

impl Pace {
    /// The reviewer's pace in all their reviews, whatever the repository.
    pub async fn of_reviewer() -> laravel::Result<Self> {
        let reviewed: Vec<Reviewed> = db::table("steps")
            .select(["kind", "language", "lines_changed", "time_spent_seconds"])
            .filter(col("decision").ne(Decision::Pending))
            .filter(col("time_spent_seconds").gt(0))
            .order_by(col("id").desc())
            .limit(LAST_STEPS)
            .get()
            .await?;
        let mut pace = Self::default();

        for step in reviewed.into_iter().filter(|step| step.kind.is_reviewable()) {
            let sample = Sample {
                steps: 1,
                spent: step.time_spent_seconds.min(MAX_SECONDS),
                fixed: fixed(step.lines_changed),
            };

            add(&mut pace.by_language, (step.kind, step.language), sample);
            add(&mut pace.by_kind, step.kind, sample);
            pace.overall = pace.overall.plus(sample);
        }

        Ok(pace)
    }

    /// How many seconds a step should take: the fixed time at the reviewer's pace on steps of its kind and language, or
    /// on the closest there is enough of. Without any, it is the fixed time alone.
    pub fn seconds(&self, kind: StepKind, language: Option<&str>, lines_changed: u32) -> u32 {
        if !kind.is_reviewable() {
            return 0;
        }

        let fixed = fixed(lines_changed);
        let samples = [
            self.by_language.get(&(kind, language.map(str::to_owned))),
            self.by_kind.get(&kind),
            Some(&self.overall),
        ];

        match samples
            .into_iter()
            .flatten()
            .find(|sample| sample.steps >= ENOUGH_STEPS)
        {
            Some(sample) => (f64::from(fixed) * f64::from(sample.spent) / f64::from(sample.fixed)).ceil() as u32,
            None => fixed,
        }
    }
}

impl Sample {
    fn plus(self, other: Self) -> Self {
        Self {
            steps: self.steps + other.steps,
            spent: self.spent + other.spent,
            fixed: self.fixed + other.fixed,
        }
    }
}

fn add<K: Eq + Hash>(samples: &mut HashMap<K, Sample>, key: K, sample: Sample) {
    let current = samples.entry(key).or_default();
    *current = current.plus(sample);
}

fn fixed(lines_changed: u32) -> u32 {
    SECONDS_PER_STEP + SECONDS_PER_LINE * lines_changed.min(MAX_LINES)
}
