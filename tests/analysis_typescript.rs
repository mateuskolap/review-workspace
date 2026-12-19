mod support;

use app::analysis::StepDraft;
use app::models::{ChangeType, SymbolKind};
use laravel::testing::prelude::*;
use support::script::{added, change, depends_on, index_of, names, step, tested_by};

fn kind_of(steps: &[StepDraft], name: &str) -> Option<SymbolKind> {
    step(steps, name).symbol_kind
}

const SHAPES: &str = "export interface Shape {
    area(): number;
}

export type Unit = 'cm' | 'in';

export enum Color {
    Red,
    Blue,
}

/** A circle. */
export abstract class Circle implements Shape {
    radius = 1;

    abstract describe(): string;

    area(): number {
        return 3 * this.radius * this.radius;
    }

    grow = (by: number): void => {
        this.radius += by;
    };
}

export function paint(color: Color): string {
    return String(color);
}

export const double = (value: number): number => value * 2;

const half = function (value: number): number {
    return value / 2;
};

export default function main(): void {}
";

#[laravel::test]
async fn each_kind_of_typescript_symbol_gets_a_step(_app: Application) {
    let steps = added(&[("src/shapes.ts", SHAPES)]).await;

    assert_eq!(kind_of(&steps, "Shape"), Some(SymbolKind::Interface));
    assert_eq!(kind_of(&steps, "Unit"), Some(SymbolKind::TypeAlias));
    assert_eq!(kind_of(&steps, "Color"), Some(SymbolKind::Enum));
    assert_eq!(kind_of(&steps, "Circle"), Some(SymbolKind::Class));
    assert_eq!(kind_of(&steps, "Circle.area"), Some(SymbolKind::Method));
    assert_eq!(kind_of(&steps, "Circle.grow"), Some(SymbolKind::Method));
    assert_eq!(kind_of(&steps, "paint"), Some(SymbolKind::Function));
    assert_eq!(kind_of(&steps, "double"), Some(SymbolKind::Function));
    assert_eq!(kind_of(&steps, "half"), Some(SymbolKind::Function));
    assert_eq!(kind_of(&steps, "main"), Some(SymbolKind::Function));
    assert!(steps.iter().all(|step| step.language == Some("typescript")));

    // An abstract method has no code of its own: it is one of its class's lines...
    assert!(!names(&steps).contains(&"Circle.describe"));
    assert!(
        step(&steps, "Circle")
            .diff
            .contains("+    abstract describe(): string;")
    );
    assert!(step(&steps, "Circle").diff.contains("+/** A circle. */"));
    assert!(step(&steps, "double").diff.contains("+export const double"));
}

#[laravel::test]
async fn a_new_class_comes_before_its_methods(_app: Application) {
    let steps = added(&[("src/shapes.ts", SHAPES)]).await;

    assert_eq!(depends_on(&steps, "Circle"), ["Shape"]);
    assert_eq!(depends_on(&steps, "Circle.area"), ["Shape", "Circle"]);
    assert_eq!(depends_on(&steps, "paint"), ["Color"]);
    assert!(index_of(&steps, "Circle") < index_of(&steps, "Circle.area"));
}

const STORE: &str = "export class Store {
    load(): number {
        return 1;
    }

    save(): number {
        return 2;
    }
}
";

const STORE_AFTER: &str = "export class Store {
    load(): number {
        return 10;
    }

    clear(): number {
        return 0;
    }
}
";

#[laravel::test]
async fn a_changed_class_gets_steps_only_for_what_changed_in_it(_app: Application) {
    let steps = change(&[("src/store.ts", STORE)], &[("src/store.ts", STORE_AFTER)]).await;

    let script: Vec<(&str, ChangeType)> = steps
        .iter()
        .map(|step| (step.symbol_name.as_deref().unwrap_or_default(), step.change_type))
        .collect();

    assert_eq!(
        script,
        [
            ("Store.load", ChangeType::Modified),
            ("Store.save", ChangeType::Deleted),
            ("Store.clear", ChangeType::Added),
        ]
    );
}

#[laravel::test]
async fn a_symbol_waits_for_what_it_imports(_app: Application) {
    let cart =
        "export function total(): number {\n    return 3;\n}\n\nexport function count(): number {\n    return 1;\n}\n";
    let api = "export function load(): number {\n    return 1;\n}\n";
    let checkout = "import { total as sum } from '../cart';
import { count } from '@/cart';
import * as api from './api';

export function checkout(): number {
    return sum() + count() + api.load();
}
";
    let steps = added(&[
        ("resources/js/pages/checkout.ts", checkout),
        ("resources/js/pages/api.ts", api),
        ("resources/js/cart.ts", cart),
    ])
    .await;

    assert_eq!(depends_on(&steps, "checkout"), ["total", "count", "load"]);
    assert_eq!(names(&steps).last(), Some(&"checkout"));
}

#[laravel::test]
async fn a_folder_import_reaches_its_index_file(_app: Application) {
    let steps = added(&[
        (
            "src/app.ts",
            "import { boot } from './kernel';\n\nexport const start = () => boot();\n",
        ),
        ("src/kernel/index.ts", "export function boot(): void {}\n"),
    ])
    .await;

    assert_eq!(depends_on(&steps, "start"), ["boot"]);
}

#[laravel::test]
async fn this_static_calls_and_super_resolve_to_their_classes(_app: Application) {
    let base = "export class Model {
    save(): boolean {
        return true;
    }
}
";
    let post = "import { Model } from './model';

export class Post extends Model {
    publish(): boolean {
        return this.check() && super.save() && Post.draft();
    }

    check(): boolean {
        return true;
    }

    static draft(): boolean {
        return new Model().save();
    }
}
";
    let steps = added(&[("src/model.ts", base), ("src/post.ts", post)]).await;

    assert_eq!(depends_on(&steps, "Post"), ["Model"]);
    assert_eq!(
        depends_on(&steps, "Post.publish"),
        ["Model", "Model.save", "Post", "Post.check", "Post.draft"]
    );
    assert_eq!(depends_on(&steps, "Post.draft"), ["Model", "Model.save", "Post"]);
}

#[laravel::test]
async fn a_component_depends_on_the_components_it_renders(_app: Application) {
    let pill = "export default function Pill({ label }: { label: string }) {\n    return <span>{label}</span>;\n}\n";
    let page = "import Pill from '@/components/Pill';

export default function Show() {
    return (
        <div>
            <Pill label=\"novo\" />
        </div>
    );
}
";
    let steps = added(&[
        ("resources/js/pages/Show.tsx", page),
        ("resources/js/components/Pill.tsx", pill),
    ])
    .await;

    assert_eq!(depends_on(&steps, "Show"), ["Pill"]);
    assert!(steps.iter().all(|step| step.language == Some("tsx")));
}

#[laravel::test]
async fn javascript_files_are_analyzed_and_imported_from_typescript(_app: Application) {
    let format = "export function format(value) {\n    return `${value}`;\n}\n";
    let button =
        "import { format } from './format.js';\n\nexport const Button = ({ value }) => <b>{format(value)}</b>;\n";
    let steps = added(&[("src/Button.jsx", button), ("src/format.js", format)]).await;

    assert_eq!(names(&steps), ["src/Button.jsx", "format", "Button"]);
    assert!(steps.iter().all(|step| step.language == Some("javascript")));
    assert!(steps[0].diff.contains("+import { format } from './format.js';"));
    assert_eq!(depends_on(&steps, "Button"), ["format"]);

    let usage = "import { format } from './format';\n\nexport const label = (): string => format(1);\n";
    let steps = added(&[("src/label.ts", usage), ("src/format.js", format)]).await;

    assert_eq!(depends_on(&steps, "label"), ["format"]);
}

#[laravel::test]
async fn each_function_of_a_declaration_with_several_gets_a_step(_app: Application) {
    let steps = added(&[(
        "src/math.ts",
        "const one = () => 1,\n    limit = 10,\n    two = () => one() + 1;\n",
    )])
    .await;

    // The value between them is a block of its own...
    assert_eq!(names(&steps), ["one", "src/math.ts", "two"]);
    assert_eq!(depends_on(&steps, "two"), ["one"]);
}

const CART_TEST: &str = "import { describe, expect, it, test } from 'vitest';
import { total } from './cart';

describe('cart', () => {
    it('adds up its items', () => {
        expect(total()).toBe(3);
    });

    it.each([1, 2])('counts %s', (value) => {
        expect(value).toBeGreaterThan(0);
    });
});

test('runs without a target', () => {
    expect(1).toBe(1);
});
";

#[laravel::test]
async fn tests_follow_the_symbol_they_test(_app: Application) {
    let steps = added(&[
        ("src/cart.ts", "export function total(): number {\n    return 3;\n}\n"),
        ("src/order.ts", "export function order(): number {\n    return 1;\n}\n"),
        ("src/cart.test.ts", CART_TEST),
    ])
    .await;

    // The test file's imports are a block, in the file order (`cart.test.ts` comes before `cart.ts`)...
    assert_eq!(
        names(&steps),
        [
            "src/cart.test.ts",
            "total",
            "cart › adds up its items",
            "order",
            "cart › counts %s",
            "runs without a target",
        ]
    );
    assert_eq!(kind_of(&steps, "cart › adds up its items"), Some(SymbolKind::Test));
    assert_eq!(tested_by(&steps, "cart › adds up its items"), Some("total"));
    assert_eq!(tested_by(&steps, "runs without a target"), None);
}

#[laravel::test]
async fn a_describe_block_has_a_step_when_its_own_code_changes(_app: Application) {
    let before = "describe('cart', () => {\n    it('works', () => {});\n});\n";
    let after = "describe('cart', () => {\n    beforeEach(() => reset());\n\n    it('works', () => {});\n});\n";
    let steps = change(&[("src/cart.spec.ts", before)], &[("src/cart.spec.ts", after)]).await;

    assert_eq!(names(&steps), ["cart"]);
    assert_eq!(steps[0].symbol_kind, Some(SymbolKind::TestGroup));
}

#[laravel::test]
async fn test_calls_outside_test_files_are_not_tests(_app: Application) {
    let steps = added(&[("src/setup.ts", "describe('cart', () => {});\n")]).await;

    assert_eq!(names(&steps), ["src/setup.ts"]);
}

#[laravel::test]
async fn typescript_never_depends_on_symbols_of_another_language(_app: Application) {
    let steps = added(&[
        ("src/lib.rs", "pub fn shared_name() -> u8 {\n    1\n}\n"),
        ("src/caller.ts", "export const caller = () => shared_name();\n"),
    ])
    .await;

    assert!(depends_on(&steps, "caller").is_empty());
}

#[laravel::test]
async fn the_type_arguments_of_a_call_are_uses_of_their_types(_app: Application) {
    let steps = added(&[(
        "src/steps.ts",
        "export interface Step {\n    id: number;\n}\n\nexport function load() {\n    return parse<Step>('[]');\n}\n",
    )])
    .await;

    assert_eq!(depends_on(&steps, "load"), ["Step"]);
}
