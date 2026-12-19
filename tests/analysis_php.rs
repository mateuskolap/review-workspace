mod support;

use app::analysis::StepDraft;
use app::models::{ChangeType, StepKind, SymbolKind};
use laravel::testing::prelude::*;
use support::script::{added, change, depends_on, index_of, names, step, tested_by};

fn kind_of(steps: &[StepDraft], name: &str) -> Option<SymbolKind> {
    step(steps, name).symbol_kind
}

const SHOP: &str = r#"<?php

namespace App\Shop;

interface Priced
{
    public function price(): int;
}

trait Discounts
{
    public function discount(): int
    {
        return 0;
    }
}

enum Status: string
{
    case Open = 'open';

    public function label(): string
    {
        return ucfirst($this->value);
    }
}

/** A shopping cart. */
abstract class Cart implements Priced
{
    use Discounts;

    private array $items = [];

    abstract public function owner(): string;

    #[Pure]
    public function total(): int
    {
        return count($this->items) - $this->discount();
    }
}

function format_price(int $cents): string
{
    return number_format($cents / 100, 2);
}
"#;

#[laravel::test]
async fn each_kind_of_php_symbol_gets_a_step(_app: Application) {
    let steps = added(&[("src/Shop.php", SHOP)]).await;

    assert_eq!(kind_of(&steps, "Priced"), Some(SymbolKind::Interface));
    assert_eq!(kind_of(&steps, "Discounts"), Some(SymbolKind::Trait));
    assert_eq!(kind_of(&steps, "Discounts::discount"), Some(SymbolKind::Method));
    assert_eq!(kind_of(&steps, "Status"), Some(SymbolKind::Enum));
    assert_eq!(kind_of(&steps, "Status::label"), Some(SymbolKind::Method));
    assert_eq!(kind_of(&steps, "Cart"), Some(SymbolKind::Class));
    assert_eq!(kind_of(&steps, "Cart::total"), Some(SymbolKind::Method));
    assert_eq!(kind_of(&steps, "format_price"), Some(SymbolKind::Function));
    assert!(steps.iter().all(|step| step.language == Some("php")));

    // An abstract method has no code of its own: it is one of its class's lines...
    assert!(!names(&steps).contains(&"Cart::owner"));
    assert!(
        step(&steps, "Cart")
            .diff
            .contains("+    abstract public function owner(): string;")
    );
    assert!(step(&steps, "Cart").diff.contains("+/** A shopping cart. */"));
    assert!(step(&steps, "Cart::total").diff.contains("+    #[Pure]"));
}

#[laravel::test]
async fn a_new_class_comes_before_its_methods(_app: Application) {
    let steps = added(&[("src/Shop.php", SHOP)]).await;

    // The class uses its interface and trait, and its methods use the class...
    assert_eq!(depends_on(&steps, "Cart"), ["Priced", "Discounts"]);
    assert!(depends_on(&steps, "Cart::total").contains(&"Cart"));
    assert!(depends_on(&steps, "Cart::total").contains(&"Discounts::discount"));
    assert!(index_of(&steps, "Cart") < index_of(&steps, "Cart::total"));
}

const SERVICE: &str = "<?php

namespace App\\Shop;

class Service
{
    public function first(): int
    {
        return 1;
    }

    public function second(): int
    {
        return 2;
    }
}
";

const SERVICE_AFTER: &str = "<?php

namespace App\\Shop;

class Service
{
    public function first(): int
    {
        return 10;
    }

    public function third(): int
    {
        return 3;
    }
}
";

#[laravel::test]
async fn a_changed_class_gets_steps_only_for_what_changed_in_it(_app: Application) {
    let steps = change(&[("src/Service.php", SERVICE)], &[("src/Service.php", SERVICE_AFTER)]).await;

    let script: Vec<(&str, ChangeType)> = steps
        .iter()
        .map(|step| (step.symbol_name.as_deref().unwrap_or_default(), step.change_type))
        .collect();

    assert_eq!(
        script,
        [
            ("Service::first", ChangeType::Modified),
            ("Service::second", ChangeType::Deleted),
            ("Service::third", ChangeType::Added),
        ]
    );
}

#[laravel::test]
async fn a_changed_class_header_gets_a_step_of_its_own(_app: Application) {
    let after = SERVICE.replace("class Service\n", "final class Service extends Base\n");
    let steps = change(&[("src/Service.php", SERVICE)], &[("src/Service.php", &after)]).await;

    assert_eq!(names(&steps), ["Service"]);
    assert_eq!(steps[0].change_type, ChangeType::Modified);
}

const CART: &str = "<?php

namespace App\\Models;

class Cart
{
    public function total(): int
    {
        return 3;
    }
}
";

const CHECKOUT: &str = "<?php

namespace App\\Services;

use App\\Models\\Cart;
use App\\Models\\Cart as Basket;

class Checkout
{
    public function run(Cart $cart): int
    {
        return $cart->total();
    }

    public function again(): int
    {
        return $this->run(new Basket());
    }
}
";

#[laravel::test]
async fn a_symbol_waits_for_what_it_imports_with_use(_app: Application) {
    let steps = added(&[("app/Services/Checkout.php", CHECKOUT), ("app/Models/Cart.php", CART)]).await;

    // `depends_on` lists the steps in script order...
    assert_eq!(depends_on(&steps, "Checkout::run"), ["Cart", "Cart::total", "Checkout"]);
    assert_eq!(
        depends_on(&steps, "Checkout::again"),
        ["Cart", "Checkout", "Checkout::run"]
    );
    assert!(index_of(&steps, "Cart::total") < index_of(&steps, "Checkout::run"));
}

const MODELS: &str = "<?php

namespace App\\Models;

class Model
{
    public static function make(): static
    {
        return new static();
    }

    public function save(): bool
    {
        return true;
    }
}
";

const POST: &str = "<?php

namespace App\\Models;

class Post extends Model
{
    const LIMIT = 3;

    public function publish(): bool
    {
        return $this->check() && self::LIMIT > 0 && parent::save() && static::draft();
    }

    public function check(): bool
    {
        return Model::make() !== null;
    }

    public static function draft(): bool
    {
        return true;
    }
}
";

#[laravel::test]
async fn this_self_static_and_parent_resolve_to_their_classes(_app: Application) {
    let steps = added(&[("app/Models/Model.php", MODELS), ("app/Models/Post.php", POST)]).await;

    // `Model` comes from the same namespace without a `use`...
    assert_eq!(depends_on(&steps, "Post"), ["Model"]);
    assert_eq!(
        depends_on(&steps, "Post::publish"),
        ["Model", "Model::save", "Post", "Post::check", "Post::draft"]
    );
    assert_eq!(depends_on(&steps, "Post::check"), ["Model", "Model::make", "Post"]);
}

#[laravel::test]
async fn a_namespace_tells_apart_classes_with_the_same_name(_app: Application) {
    let helper = |namespace: &str| {
        format!(
            "<?php\n\nnamespace App\\{namespace};\n\nclass Helper\n{{\n    public static function make(): int\n    {{\n        return 1;\n    }}\n}}\n"
        )
    };
    let user = "<?php

namespace App\\Admin;

function boot(): int
{
    return Helper::make();
}
";
    let steps = added(&[
        ("src/Admin/Helper.php", &helper("Admin")),
        ("src/Site/Helper.php", &helper("Site")),
        ("src/Admin/boot.php", user),
    ])
    .await;

    let boot = step(&steps, "boot");
    let used: Vec<&str> = boot
        .depends_on
        .iter()
        .map(|&used| steps[used].file_path.as_str())
        .collect();

    assert_eq!(used, ["src/Admin/Helper.php"]);
}

const PEST: &str = "<?php

use App\\Models\\Cart;

beforeEach(function () {
    $this->seed();
});

describe('cart', function () {
    it('adds up its items', function () {
        $cart = new Cart();

        expect($cart->total())->toBe(3);
    });

    test('starts empty', fn () => expect(true)->toBeTrue())->skip();
});

test('runs without a target', function () {
    expect(1)->toBe(1);
});
";

#[laravel::test]
async fn pest_tests_follow_the_symbol_they_test(_app: Application) {
    let steps = added(&[
        ("app/Models/Cart.php", CART),
        (
            "app/Models/Order.php",
            "<?php\n\nnamespace App\\Models;\n\nfunction order(): int\n{\n    return 1;\n}\n",
        ),
        ("tests/Unit/CartTest.php", PEST),
    ])
    .await;

    // The lines of a file outside its symbols (`<?php`, `namespace`, `use`) are a block, as Rust's `use` are...
    assert_eq!(
        names(&steps),
        [
            "app/Models/Cart.php",
            "Cart",
            "Cart::total",
            "cart › adds up its items",
            "app/Models/Order.php",
            "order",
            "tests/Unit/CartTest.php",
            "cart › starts empty",
            "runs without a target",
        ]
    );
    assert_eq!(kind_of(&steps, "cart › adds up its items"), Some(SymbolKind::Test));
    assert_eq!(tested_by(&steps, "cart › adds up its items"), Some("Cart::total"));
    assert_eq!(tested_by(&steps, "runs without a target"), None);

    // The `beforeEach` outside any test is part of the test file's block...
    assert_eq!(steps[6].kind, StepKind::Hunk);
    assert!(steps[6].diff.contains("+beforeEach(function () {"));
}

#[laravel::test]
async fn a_describe_block_has_a_step_when_its_own_code_changes(_app: Application) {
    let before = "<?php

describe('cart', function () {
    it('works', fn () => true);
});
";
    let after = "<?php

describe('cart', function () {
    beforeEach(fn () => $this->seed());

    it('works', fn () => true);
});
";
    let steps = change(&[("tests/CartTest.php", before)], &[("tests/CartTest.php", after)]).await;

    assert_eq!(names(&steps), ["cart"]);
    assert_eq!(steps[0].symbol_kind, Some(SymbolKind::TestGroup));
}

const PHPUNIT: &str = "<?php

namespace Tests\\Feature;

use App\\Models\\Cart;
use Tests\\TestCase;

class CartTest extends TestCase
{
    public function test_it_adds_up_its_items(): void
    {
        $this->assertSame(3, (new Cart())->total());
    }
}
";

#[laravel::test]
async fn phpunit_test_methods_follow_the_symbol_they_test(_app: Application) {
    let steps = added(&[("tests/Feature/CartTest.php", PHPUNIT), ("app/Models/Cart.php", CART)]).await;

    // The test class is test code too, and a helper of the test that uses it, so it comes first...
    assert_eq!(
        names(&steps),
        [
            "app/Models/Cart.php",
            "Cart",
            "Cart::total",
            "CartTest",
            "CartTest::test_it_adds_up_its_items",
            "tests/Feature/CartTest.php",
        ]
    );
    assert_eq!(
        tested_by(&steps, "CartTest::test_it_adds_up_its_items"),
        Some("Cart::total")
    );
}

#[laravel::test]
async fn php_never_depends_on_symbols_of_another_language(_app: Application) {
    let steps = added(&[
        ("src/lib.rs", "pub fn shared_name() -> u8 {\n    1\n}\n"),
        (
            "src/caller.php",
            "<?php\n\nfunction caller(): int\n{\n    return shared_name();\n}\n",
        ),
    ])
    .await;

    assert!(depends_on(&steps, "caller").is_empty());
}

#[laravel::test]
async fn blade_templates_are_blocks(_app: Application) {
    let steps = added(&[(
        "resources/views/welcome.blade.php",
        "<div>\n    @if ($user)\n        {{ $user->name }}\n    @endif\n</div>\n",
    )])
    .await;

    assert_eq!(names(&steps), ["resources/views/welcome.blade.php"]);
    assert_eq!(steps[0].kind, StepKind::Hunk);
    assert_eq!(steps[0].language, None);
}
