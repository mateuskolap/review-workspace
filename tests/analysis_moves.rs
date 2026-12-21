mod support;

use app::models::{ChangeType, StepKind};
use laravel::testing::prelude::*;
use support::script::{change, names, step};

const TOTAL: &str = "\
pub fn total(prices: &[u32]) -> u32 {
    let mut sum = 0;

    for price in prices {
        sum += price;
    }

    sum
}
";

#[laravel::test]
async fn a_function_moved_to_another_file_without_changes_is_one_collapsed_step(_app: Application) {
    let steps = change(
        &[
            ("src/cart.rs", &format!("pub fn kept() -> u8 {{\n    1\n}}\n\n{TOTAL}")),
            ("src/prices.rs", "pub fn other() -> u8 {\n    2\n}\n"),
        ],
        &[
            ("src/cart.rs", "pub fn kept() -> u8 {\n    1\n}\n"),
            (
                "src/prices.rs",
                &format!("pub fn other() -> u8 {{\n    2\n}}\n\n{TOTAL}"),
            ),
        ],
    )
    .await;

    assert_eq!(names(&steps), ["total"]);

    let moved = step(&steps, "total");

    assert_eq!(moved.kind, StepKind::Moved);
    assert_eq!(moved.change_type, ChangeType::Moved);
    assert_eq!(moved.file_path, "src/prices.rs");
    assert_eq!(moved.previous_file_path.as_deref(), Some("src/cart.rs"));
    assert_eq!(moved.previous_symbol_name, None);

    // The diff is still there for whoever opens it, under each file...
    assert!(moved.diff.starts_with("diff --git a/src/cart.rs b/src/cart.rs\n"));
    assert!(moved.diff.contains("diff --git a/src/prices.rs b/src/prices.rs\n"));
}

#[laravel::test]
async fn a_function_renamed_without_changes_is_one_collapsed_step(_app: Application) {
    let steps = change(
        &[("src/lib.rs", TOTAL)],
        &[("src/lib.rs", &TOTAL.replace("pub fn total(", "pub fn sum_of("))],
    )
    .await;

    assert_eq!(names(&steps), ["sum_of"]);

    let renamed = step(&steps, "sum_of");

    assert_eq!(renamed.kind, StepKind::Moved);
    assert_eq!(renamed.change_type, ChangeType::Renamed);
    assert_eq!(renamed.previous_symbol_name.as_deref(), Some("total"));
    assert_eq!(renamed.previous_file_path, None);
}

#[laravel::test]
async fn a_function_moved_within_its_file_is_collapsed(_app: Application) {
    let first = "pub fn first() -> u8 {\n    1\n}\n";
    let second = "pub fn second() -> u8 {\n    2\n}\n";

    let steps = change(
        &[("src/lib.rs", &format!("{TOTAL}\n{first}\n{second}"))],
        &[("src/lib.rs", &format!("{first}\n{second}\n{TOTAL}"))],
    )
    .await;

    // git keeps the longest function in place and shows the two short ones as the ones that moved...
    assert_eq!(names(&steps), ["first", "second"]);

    for moved in &steps {
        assert_eq!(moved.kind, StepKind::Moved);
        assert_eq!(moved.change_type, ChangeType::Moved);
        assert_eq!(moved.previous_file_path, None);
        assert_eq!(moved.previous_symbol_name, None);
    }
}

#[laravel::test]
async fn a_function_moved_with_changes_shows_what_changed_and_where_it_was(_app: Application) {
    let steps = change(
        &[
            ("src/cart.rs", &format!("pub fn kept() -> u8 {{\n    1\n}}\n\n{TOTAL}")),
            ("src/prices.rs", "pub fn other() -> u8 {\n    2\n}\n"),
        ],
        &[
            ("src/cart.rs", "pub fn kept() -> u8 {\n    1\n}\n"),
            (
                "src/prices.rs",
                &format!(
                    "pub fn other() -> u8 {{\n    2\n}}\n\n{}",
                    TOTAL.replace("sum += price;", "sum += price * 2;")
                ),
            ),
        ],
    )
    .await;

    assert_eq!(names(&steps), ["total"]);

    let moved = step(&steps, "total");

    assert_eq!(moved.kind, StepKind::Symbol);
    assert_eq!(moved.change_type, ChangeType::Modified);
    assert_eq!(moved.previous_file_path.as_deref(), Some("src/cart.rs"));
    assert_eq!(moved.lines_changed, 2);
    // The old lines are numbered as in the old file, and the new ones as in the new file...
    assert_eq!(
        moved.diff,
        concat!(
            "@@ -6,7 +6,7 @@\n",
            "     let mut sum = 0;\n",
            " \n",
            "     for price in prices {\n",
            "-        sum += price;\n",
            "+        sum += price * 2;\n",
            "     }\n",
            " \n",
            "     sum\n",
        )
    );
}

#[laravel::test]
async fn a_method_moved_to_another_type_keeps_its_old_name(_app: Application) {
    let body = "    pub fn total(&self) -> u32 {\n        self.0 + 1\n    }\n";

    let steps = change(
        &[(
            "src/lib.rs",
            &format!("pub struct Cart(u32);\n\nimpl Cart {{\n{body}}}\n\npub struct Order(u32);\n"),
        )],
        &[(
            "src/lib.rs",
            &format!("pub struct Cart(u32);\n\npub struct Order(u32);\n\nimpl Order {{\n{body}}}\n"),
        )],
    )
    .await;

    let moved = step(&steps, "Order::total");

    assert_eq!(moved.kind, StepKind::Moved);
    assert_eq!(moved.change_type, ChangeType::Moved);
    assert_eq!(moved.previous_symbol_name.as_deref(), Some("Cart::total"));
}

#[laravel::test]
async fn unrelated_symbols_that_come_and_go_are_not_paired(_app: Application) {
    let steps = change(
        &[("src/lib.rs", "pub fn alpha() -> u8 {\n    1\n}\n")],
        &[(
            "src/lib.rs",
            "pub fn beta() -> String {\n    String::from(\"beta\")\n}\n",
        )],
    )
    .await;

    assert_eq!(step(&steps, "alpha").change_type, ChangeType::Deleted);
    assert_eq!(step(&steps, "beta").change_type, ChangeType::Added);
}

#[laravel::test]
async fn a_symbol_that_could_be_one_of_many_is_not_paired(_app: Application) {
    let steps = change(
        &[(
            "src/lib.rs",
            "pub fn one() -> u8 {\n    0\n}\n\npub fn two() -> u8 {\n    0\n}\n\npub fn kept() {}\n",
        )],
        &[("src/lib.rs", "pub fn kept() {}\n\npub fn three() -> u8 {\n    0\n}\n")],
    )
    .await;

    assert_eq!(step(&steps, "one").change_type, ChangeType::Deleted);
    assert_eq!(step(&steps, "two").change_type, ChangeType::Deleted);
    assert_eq!(step(&steps, "three").change_type, ChangeType::Added);
}

#[laravel::test]
async fn a_typescript_function_moved_to_another_module_is_collapsed(_app: Application) {
    let format = "export function formatPrice(cents: number): string {\n    return (cents / 100).toFixed(2);\n}\n";

    let steps = change(
        &[
            (
                "src/cart.ts",
                &format!("export const items: number[] = [];\n\n{format}"),
            ),
            ("src/money.ts", "export const currency = 'BRL';\n"),
        ],
        &[
            ("src/cart.ts", "export const items: number[] = [];\n"),
            ("src/money.ts", &format!("export const currency = 'BRL';\n\n{format}")),
        ],
    )
    .await;

    let moved = step(&steps, "formatPrice");

    assert_eq!(moved.kind, StepKind::Moved);
    assert_eq!(moved.file_path, "src/money.ts");
    assert_eq!(moved.previous_file_path.as_deref(), Some("src/cart.ts"));
}
