//! What the analysis makes of a change it only knows by the lines of its patch.

mod support;

use app::analysis::{StepDraft, analyze_patch};
use app::git::patch::Patch;
use app::models::{ChangeType, SymbolKind};
use laravel::testing::prelude::*;
use support::GitRepository;
use support::script::{depends_on, names, step};

/// The script of the patch `git format-patch` makes of the change, as nothing else is known of the code.
async fn patched(before: &[(&str, &str)], after: &[(&str, &str)]) -> Vec<StepDraft> {
    let git = GitRepository::new().await;
    git.commit_files("Before", before).await;
    git.commit_files("After", after).await;

    script(&git.format_patch(1).await)
}

fn script(patch: &str) -> Vec<StepDraft> {
    analyze_patch(&Patch::read(patch).expect("a patch").changes())
}

/// Lines of a body long enough to leave its declaration out of the patch.
fn filler(line: &str) -> String {
    (1..=12)
        .map(|number| format!("{}\n", line.replace('#', &number.to_string())))
        .collect()
}

#[laravel::test]
async fn a_change_in_the_middle_of_a_function_belongs_to_it(_app: Application) {
    let body = filler("    let a# = #;");
    let before = format!("pub fn first() {{}}\n\npub fn total() -> u8 {{\n{body}    a1\n}}\n\npub fn last() {{}}\n");
    let after = before.replace("    a1\n", "    a1 + a2\n");

    let steps = patched(&[("src/lib.rs", &before)], &[("src/lib.rs", &after)]).await;

    assert_eq!(names(&steps), ["total"]);
    assert_eq!(steps[0].symbol_kind, Some(SymbolKind::Function));
    assert_eq!(steps[0].change_type, ChangeType::Modified);
}

#[laravel::test]
async fn a_method_the_patch_does_not_name_is_its_type(_app: Application) {
    let body = filler("        let a# = #;");
    let before = format!(
        "pub struct Cart;\n\nimpl Cart {{\n    pub fn total(&self) -> u8 {{\n{body}        1\n    }}\n\n    \
         pub fn count(&self) -> u8 {{\n        2\n    }}\n}}\n"
    );
    let after = before
        .replace("        1\n    }", "        self.count()\n    }")
        .replace("        2\n    }", "        3\n    }");

    // Of `total` the patch has only the last lines, under a header that tells the `impl` they are in...
    let steps = patched(&[("src/cart.rs", &before)], &[("src/cart.rs", &after)]).await;

    assert_eq!(names(&steps), ["impl Cart", "Cart::count"]);
    assert_eq!(steps[0].change_type, ChangeType::Modified);
}

#[laravel::test]
async fn new_files_are_analyzed_whole(_app: Application) {
    let steps = patched(
        &[("README.md", "# Project\n")],
        &[
            (
                "src/cart.rs",
                "use crate::price::price;\n\npub fn total() -> u8 {\n    price()\n}\n",
            ),
            ("src/price.rs", "pub fn price() -> u8 {\n    1\n}\n"),
        ],
    )
    .await;

    assert_eq!(names(&steps), ["src/cart.rs", "price", "total"]);
    assert_eq!(depends_on(&steps, "total"), ["price"]);
    assert_eq!(step(&steps, "total").change_type, ChangeType::Added);
}

#[laravel::test]
async fn a_symbol_the_patch_adds_or_removes_is_known_as_such(_app: Application) {
    let body = filler("    let a# = #;");
    let before = format!("pub fn kept() {{\n{body}}}\n\npub fn gone() -> u8 {{\n    1\n}}\n");
    let after =
        format!("pub fn kept() {{\n{body}}}\n\npub fn new(name: &str) -> String {{\n    name.to_uppercase()\n}}\n");

    let steps = patched(&[("src/lib.rs", &before)], &[("src/lib.rs", &after)]).await;

    assert_eq!(step(&steps, "new").change_type, ChangeType::Added);
    assert_eq!(step(&steps, "gone").change_type, ChangeType::Deleted);
}

#[laravel::test]
async fn php_methods_are_found_with_and_without_the_class_in_sight(_app: Application) {
    let body = filler("        $a# = #;");
    let before = format!(
        "<?php\n\nnamespace App;\n\nclass Cart\n{{\n    public function total(): int\n    {{\n{body}        return 1;\n    \
         }}\n}}\n"
    );
    let after = before.replace("return 1;", "return 2;");
    let git = GitRepository::new().await;
    git.commit_files("Before", &[("app/Cart.php", &before)]).await;
    git.commit_files("After", &[("app/Cart.php", &after)]).await;

    // Git's own headers name the class, and the ones of a repository that says the file is PHP name the method...
    let by_class = script(&git.format_patch(1).await);
    git.write(".git/info/attributes", "*.php diff=php\n");
    let by_method = script(&git.format_patch(1).await);

    assert_eq!(by_class.len(), 1);
    assert_eq!(by_method.len(), 1);
    assert!(
        names(&by_method)[0].ends_with("total"),
        "the method in {:?}",
        names(&by_method)
    );
    assert_eq!(by_method[0].symbol_kind, Some(SymbolKind::Method));
}

#[laravel::test]
async fn components_and_vue_files_are_found(_app: Application) {
    let body = filler("    const a# = #;");
    let before = format!(
        "import {{ useState }} from 'react';\n\nexport default function Cart({{ items }}: Props) {{\n{body}\n    return (\n        \
         <div>\n            <Total items={{items}} />\n        </div>\n    );\n}}\n"
    );
    let after = before.replace("<Total items={items} />", "<Total items={items} compact />");
    let vue = |title: &str| {
        format!(
            "<script setup lang=\"ts\">\nconst title = '{title}';\n</script>\n\n<template>\n    <h1>{{{{ title }}}}</h1>\n</template>\n"
        )
    };

    let steps = patched(
        &[("Cart.tsx", &before), ("Title.vue", &vue("a"))],
        &[("Cart.tsx", &after), ("Title.vue", &vue("b"))],
    )
    .await;

    assert_eq!(step(&steps, "Cart").change_type, ChangeType::Modified);
    assert!(steps.iter().any(|step| step.file_path == "Title.vue"));
}

#[test]
fn a_change_nobody_can_place_is_still_a_step() {
    let steps = script(
        "--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -100,3 +100,3 @@\n     }\n-    } else { [(\n+    ))) else {\n     let x;\n",
    );

    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].file_path, "src/lib.rs");
}

#[laravel::test]
async fn the_next_patch_has_only_the_symbols_it_changed(_app: Application) {
    let git = GitRepository::new().await;
    let cart = |total: &str, discount: &str| {
        format!("pub fn total() -> u8 {{\n    {total}\n}}\n\npub fn discount() -> u8 {{\n    {discount}\n}}\n")
    };
    git.commit_files("Add the cart", &[("src/cart.rs", &cart("1", "1"))])
        .await;
    let first = Patch::read(&git.format_patch(1).await).expect("a patch");

    git.git(&["reset", "--hard", "HEAD~1"]).await;
    git.commit_files("Add the cart", &[("src/cart.rs", &cart("2", "1"))])
        .await;
    let second = Patch::read(&git.format_patch(1).await).expect("a patch");

    let steps = analyze_patch(&second.since(&first));

    assert_eq!(names(&steps), ["total"]);
    assert_eq!(steps[0].change_type, ChangeType::Modified);
}
