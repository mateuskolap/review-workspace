mod support;

use app::analysis::{Link, StepDraft};
use app::models::{ChangeType, SymbolKind};
use laravel::testing::prelude::*;
use support::script::{change, index_of, step};

/// The links as (name, file, line, position of its step) to compare them at a glance.
fn found(links: &[Link]) -> Vec<(&str, &str, u32, Option<usize>)> {
    links
        .iter()
        .map(|link| (link.symbol_name.as_str(), link.file_path.as_str(), link.line, link.step))
        .collect()
}

fn names(links: &[Link]) -> Vec<&str> {
    links.iter().map(|link| link.symbol_name.as_str()).collect()
}

const LIBRARY: &str = "\
pub fn helper() -> u8 {
    1
}

pub fn compute() -> u8 {
    helper() + 1
}

pub fn report() -> String {
    compute().to_string()
}
";

#[laravel::test]
async fn callers_and_callees_include_symbols_that_did_not_change(_app: Application) {
    let steps = change(
        &[("src/lib.rs", LIBRARY)],
        &[("src/lib.rs", &LIBRARY.replace("helper() + 1", "helper() + 2"))],
    )
    .await;

    let compute = step(&steps, "compute");

    assert_eq!(found(&compute.callers), [("report", "src/lib.rs", 9, None)]);
    assert_eq!(found(&compute.callees), [("helper", "src/lib.rs", 1, None)]);
    assert_eq!(compute.callers[0].symbol_kind, SymbolKind::Function);
}

#[laravel::test]
async fn a_link_to_a_symbol_that_changed_leads_to_its_step(_app: Application) {
    let after = LIBRARY
        .replace("    1\n", "    10\n")
        .replace("helper() + 1", "helper() + 2");
    let steps = change(&[("src/lib.rs", LIBRARY)], &[("src/lib.rs", &after)]).await;

    let (helper, compute) = (index_of(&steps, "helper"), index_of(&steps, "compute"));

    assert_eq!(steps[compute].callees[0].step, Some(helper));
    assert_eq!(steps[helper].callers[0].step, Some(compute));
}

#[laravel::test]
async fn callers_are_found_across_files_through_imports(_app: Application) {
    let steps = change(
        &[
            ("src/cart.rs", "pub fn total() -> u8 {\n    1\n}\n"),
            (
                "src/checkout.rs",
                "use crate::cart::total;\n\npub fn checkout() -> u8 {\n    total()\n}\n",
            ),
            ("src/lib.rs", "pub mod cart;\npub mod checkout;\n"),
        ],
        &[("src/cart.rs", "pub fn total() -> u8 {\n    2\n}\n")],
    )
    .await;

    assert_eq!(
        found(&step(&steps, "total").callers),
        [("checkout", "src/checkout.rs", 3, None)]
    );
}

#[laravel::test]
async fn a_removed_function_still_referenced_lists_where_it_is_used(_app: Application) {
    let after = "\
pub fn compute() -> u8 {
    helper() + 1
}

pub fn report() -> String {
    compute().to_string()
}
";
    let steps = change(&[("src/lib.rs", LIBRARY)], &[("src/lib.rs", after)]).await;

    let helper = step(&steps, "helper");

    assert_eq!(helper.change_type, ChangeType::Deleted);
    assert_eq!(found(&helper.callers), [("compute", "src/lib.rs", 1, None)]);
}

#[laravel::test]
async fn a_removed_function_nobody_uses_has_no_callers(_app: Application) {
    let after = "\
pub fn compute() -> u8 {
    2
}

pub fn report() -> String {
    compute().to_string()
}
";
    let steps = change(&[("src/lib.rs", LIBRARY)], &[("src/lib.rs", after)]).await;

    // The old `compute` called it, but that code is gone...
    assert!(step(&steps, "helper").callers.is_empty());
}

#[laravel::test]
async fn the_members_of_a_type_are_not_its_callers(_app: Application) {
    let before = "\
pub struct Cart(u8);

impl Cart {
    pub fn total(&self) -> u8 {
        self.0
    }
}

pub fn open() -> Cart {
    Cart(0)
}
";
    let steps = change(
        &[("src/lib.rs", before)],
        &[(
            "src/lib.rs",
            &before.replace("pub struct Cart(u8);", "pub struct Cart(pub u8);"),
        )],
    )
    .await;

    assert_eq!(names(&step(&steps, "Cart").callers), ["open"]);
}

#[laravel::test]
async fn php_callers_and_callees(_app: Application) {
    let cart = r#"<?php

namespace App;

class Cart
{
    public function total(): int
    {
        return $this->count() * 2;
    }

    public function count(): int
    {
        return 1;
    }
}
"#;
    let checkout = r#"<?php

namespace App;

function checkout(): int
{
    return (new Cart())->total();
}
"#;

    let steps = change(
        &[("src/Cart.php", cart), ("src/checkout.php", checkout)],
        &[("src/Cart.php", &cart.replace("* 2", "* 3"))],
    )
    .await;

    let total = step(&steps, "Cart::total");

    assert_eq!(found(&total.callers), [("checkout", "src/checkout.php", 5, None)]);
    assert_eq!(found(&total.callees), [("Cart::count", "src/Cart.php", 12, None)]);
}

#[laravel::test]
async fn typescript_callers_and_callees(_app: Application) {
    let cart = "\
import { round } from './math';

export function total(prices: number[]): number {
    return round(prices.reduce((sum, price) => sum + price, 0));
}
";
    let steps = change(
        &[
            ("src/math.ts", "export function round(value: number): number {\n    return Math.round(value);\n}\n"),
            ("src/cart.ts", cart),
            (
                "src/checkout.ts",
                "import { total } from './cart';\n\nexport function checkout(): number {\n    return total([1, 2]);\n}\n",
            ),
        ],
        &[("src/cart.ts", &cart.replace(", 0)", ", 1)"))],
    )
    .await;

    let total = step(&steps, "total");

    assert_eq!(found(&total.callers), [("checkout", "src/checkout.ts", 3, None)]);
    assert_eq!(found(&total.callees), [("round", "src/math.ts", 1, None)]);
}

#[laravel::test]
async fn vue_templates_call_the_components_they_render(_app: Application) {
    let item = r#"<script setup lang="ts">
const props = defineProps<{ name: string }>();
</script>

<template>
    <li>{{ name }}</li>
</template>
"#;
    let list = r#"<script setup lang="ts">
import CartItem from './CartItem.vue';
</script>

<template>
    <ul>
        <CartItem name="one" />
    </ul>
</template>
"#;

    let steps = change(
        &[("src/CartItem.vue", item), ("src/CartList.vue", list)],
        &[(
            "src/CartItem.vue",
            &item.replace("name: string", "name: string; price: number"),
        )],
    )
    .await;

    let props: &StepDraft = step(&steps, "CartItem.props");

    // Its own template reads the props too...
    assert_eq!(
        found(&props.callers),
        [
            ("CartItem <template>", "src/CartItem.vue", 5, None),
            ("CartList <template>", "src/CartList.vue", 5, None),
        ]
    );
}
