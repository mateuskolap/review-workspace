use std::cell::RefCell;
use std::collections::HashMap;

use gix::bstr::{BStr, ByteSlice};
use gix::glob::pattern::Case;
use gix::glob::{Pattern, wildmatch};

use crate::analysis::Sources;

/// Lockfiles and build output that no one writes by hand, so there is nothing to review in them.
const LOCKFILES: [&str; 14] = [
    "Cargo.lock",
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "bun.lock",
    "bun.lockb",
    "composer.lock",
    "Gemfile.lock",
    "poetry.lock",
    "Pipfile.lock",
    "uv.lock",
    "go.sum",
    "flake.lock",
];

/// Decides which files are generated, from the `.gitattributes` of the reviewed commit and a few known names.
pub struct Generated<'a> {
    sources: &'a dyn Sources,
    /// The rules of each folder's `.gitattributes`, read once.
    rules: RefCell<HashMap<String, Vec<Rule>>>,
}

struct Rule {
    pattern: Pattern,
    /// Whether `linguist-generated` is set (`true`) or unset (`false`) for the files the pattern matches.
    generated: bool,
}

impl<'a> Generated<'a> {
    pub fn new(sources: &'a dyn Sources) -> Self {
        Self {
            sources,
            rules: RefCell::default(),
        }
    }

    /// An explicit `linguist-generated` in a `.gitattributes` wins over the known names; deeper folders win over outer ones.
    pub fn contains(&self, path: &str) -> bool {
        let mut verdict = None;

        for folder in folders(path) {
            let relative = &path[folder.len()..];
            let basename_start = relative.rfind('/').map(|index| index + 1);

            for rule in self.rules_in(folder).iter() {
                let matches = rule.pattern.matches_repo_relative_path(
                    BStr::new(relative),
                    basename_start,
                    Some(false),
                    Case::Sensitive,
                    wildmatch::Mode::NO_MATCH_SLASH_LITERAL,
                );

                if matches {
                    verdict = Some(rule.generated);
                }
            }
        }

        verdict.unwrap_or_else(|| is_known_generated(path))
    }

    fn rules_in(&self, folder: &str) -> std::cell::Ref<'_, Vec<Rule>> {
        if !self.rules.borrow().contains_key(folder) {
            let attributes = self
                .sources
                .after(&format!("{folder}.gitattributes"))
                .map(|text| parse_rules(&text))
                .unwrap_or_default();

            self.rules.borrow_mut().insert(folder.to_owned(), attributes);
        }

        std::cell::Ref::map(self.rules.borrow(), |rules| &rules[folder])
    }
}

/// The folders whose `.gitattributes` apply to `path`, outermost first, each with its trailing slash (the root is empty).
fn folders(path: &str) -> impl Iterator<Item = &str> {
    let slashes = path.match_indices('/').map(|(index, _)| index + 1);

    std::iter::once("").chain(slashes.map(|end| &path[..end]))
}

fn is_known_generated(path: &str) -> bool {
    let basename = path.rsplit('/').next().unwrap_or(path);

    LOCKFILES.contains(&basename) || path.starts_with("public/build/") || path.contains("/public/build/")
}

/// The patterns that set or unset `linguist-generated`, in file order. Other attributes are ignored.
fn parse_rules(text: &str) -> Vec<Rule> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();

            if line.starts_with('#') {
                return None;
            }

            let (pattern, attributes) = line.split_once(char::is_whitespace)?;
            let generated = attributes
                .split_whitespace()
                .rev()
                .find_map(|attribute| match attribute {
                    "linguist-generated" | "linguist-generated=true" => Some(true),
                    "-linguist-generated" | "linguist-generated=false" => Some(false),
                    _ => None,
                })?;

            Some(Rule {
                pattern: Pattern::from_bytes_without_negation(pattern.as_bytes().as_bstr())?,
                generated,
            })
        })
        .collect()
}
