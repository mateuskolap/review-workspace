mod support;

use app::analysis::{StepDraft, analyze};
use app::git::{CommitFiles, Snapshot};
use app::models::{ChangeType, StepKind, SymbolKind};
use laravel::testing::prelude::*;
use support::GitRepository;
use support::script::{added, change, depends_on, index_of, names, step};

fn kind_of(steps: &[StepDraft], name: &str) -> Option<SymbolKind> {
    step(steps, name).symbol_kind
}

/// The names of the steps that stand for a symbol, in script order.
fn symbols(steps: &[StepDraft]) -> Vec<&str> {
    steps.iter().filter_map(|step| step.symbol_name.as_deref()).collect()
}

const CART_ITEM: &str = r#"<script setup lang="ts">
import { computed } from 'vue';
import type { Item } from '@/types';

const props = defineProps<{ item: Item }>();
const emit = defineEmits<{ remove: [id: number] }>();

const price = computed(() => props.item.price * props.item.quantity);

function remove() {
    emit('remove', props.item.id);
}
</script>

<template>
    <li>
        {{ item.name }}: {{ price }}
        <button @click="remove">Remover</button>
    </li>
</template>

<style scoped>
li {
    display: flex;
}
</style>
"#;

const CART_LIST: &str = r#"<script setup lang="ts">
import { computed } from 'vue';
import CartItem from './CartItem.vue';
import { useCart } from '@/composables/cart';

const { items, removeItem } = useCart();
const total = computed(() => items.value.length);

function onRemove(id: number) {
    removeItem(id);
}
</script>

<template>
    <ul>
        <cart-item v-for="item in items" :key="item.id" :item="item" @remove="onRemove" />
    </ul>
    <p>{{ total }}</p>
</template>
"#;

#[laravel::test]
async fn a_child_component_comes_before_the_parent_that_renders_it(_app: Application) {
    let steps = added(&[
        ("src/components/CartItem.vue", CART_ITEM),
        ("src/components/CartList.vue", CART_LIST),
    ])
    .await;

    assert_eq!(
        symbols(&steps),
        [
            "CartItem.props",
            "CartItem.emits",
            "price",
            "remove",
            "CartItem <template>",
            "{ items, removeItem }",
            "total",
            "onRemove",
            "CartList <template>",
        ]
    );
    assert_eq!(depends_on(&steps, "price"), ["CartItem.props"]);
    assert_eq!(depends_on(&steps, "remove"), ["CartItem.props", "CartItem.emits"]);
    assert_eq!(
        depends_on(&steps, "CartItem <template>"),
        ["CartItem.props", "price", "remove"]
    );
    assert_eq!(depends_on(&steps, "total"), ["{ items, removeItem }"]);
    assert_eq!(depends_on(&steps, "onRemove"), ["{ items, removeItem }"]);
    assert_eq!(
        depends_on(&steps, "CartList <template>"),
        [
            "CartItem.props",
            "CartItem.emits",
            "CartItem <template>",
            "{ items, removeItem }",
            "total",
            "onRemove",
        ]
    );
    assert!(steps.iter().all(|step| step.language == Some("vue")));
}

#[laravel::test]
async fn the_parent_template_waits_for_the_child_even_when_its_file_comes_first(_app: Application) {
    let app = r#"<script setup lang="ts">
import Item from './components/CartItem.vue';

function onRemove(id: number) {
    console.log(id);
}
</script>

<template>
    <Item :item="first" @remove="onRemove" />
</template>
"#;
    let steps = added(&[("src/App.vue", app), ("src/components/CartItem.vue", CART_ITEM)]).await;

    // The parent's script uses nothing of the child, so the file order still puts it first...
    assert!(index_of(&steps, "onRemove") < index_of(&steps, "CartItem.props"));
    assert!(index_of(&steps, "CartItem <template>") < index_of(&steps, "App <template>"));
    assert_eq!(
        depends_on(&steps, "App <template>"),
        ["onRemove", "CartItem.props", "CartItem.emits", "CartItem <template>"]
    );
}

#[laravel::test]
async fn a_changed_contract_puts_the_templates_that_use_it_after_it(_app: Application) {
    let child = "<script setup lang=\"ts\">\ndefineProps<{ label: string }>();\n</script>\n\n<template>\n    <span>{{ label }}</span>\n</template>\n";
    let child_after = "<script setup lang=\"ts\">\ndefineProps<{ label: string; tone: string }>();\n</script>\n\n<template>\n    <span>{{ label }}</span>\n</template>\n";
    let parent = "<script setup lang=\"ts\">\nimport Pill from './Pill.vue';\n</script>\n\n<template>\n    <Pill label=\"a\" />\n</template>\n";
    let parent_after = "<script setup lang=\"ts\">\nimport Pill from './Pill.vue';\n</script>\n\n<template>\n    <Pill label=\"a\" tone=\"b\" />\n</template>\n";

    let steps = change(
        &[("src/Badge.vue", parent), ("src/Pill.vue", child)],
        &[("src/Badge.vue", parent_after), ("src/Pill.vue", child_after)],
    )
    .await;

    assert_eq!(symbols(&steps), ["Pill.props", "Badge <template>"]);
    assert_eq!(depends_on(&steps, "Badge <template>"), ["Pill.props"]);
    assert_eq!(step(&steps, "Pill.props").change_type, ChangeType::Modified);
}

#[laravel::test]
async fn each_kind_of_script_symbol_gets_a_step(_app: Application) {
    let component = r#"<script setup lang="ts">
import { computed, ref, watch, watchEffect } from 'vue';
import { useCart } from '@/composables/cart';

interface Props {
    label: string;
    size?: number;
}

const props = withDefaults(defineProps<Props>(), { size: 1 });
defineEmits(['close']);

const query = ref('');
const cart = useCart();
const { items: list, add } = useCart();
useHead({ title: 'Carrinho' });

const doubled = computed(() => props.size * 2);

watch(query, () => add());
watchEffect(() => console.log(list.value));

const format = (value: number) => `${value}`;
</script>

<template>
    <div :title="label" @click="$emit('close')">{{ format(doubled) }} {{ query }} {{ cart.total }}</div>
</template>
"#;
    let steps = added(&[("src/Panel.vue", component)]).await;

    assert_eq!(kind_of(&steps, "Props"), Some(SymbolKind::Interface));
    assert_eq!(kind_of(&steps, "Panel.props"), Some(SymbolKind::Props));
    assert_eq!(kind_of(&steps, "Panel.emits"), Some(SymbolKind::Emits));
    assert_eq!(kind_of(&steps, "cart"), Some(SymbolKind::Composable));
    assert_eq!(kind_of(&steps, "{ items: list, add }"), Some(SymbolKind::Composable));
    assert_eq!(kind_of(&steps, "useHead()"), Some(SymbolKind::Composable));
    assert_eq!(kind_of(&steps, "doubled"), Some(SymbolKind::Computed));
    assert_eq!(kind_of(&steps, "watch(query)"), Some(SymbolKind::Watcher));
    assert_eq!(kind_of(&steps, "watchEffect"), Some(SymbolKind::Watcher));
    assert_eq!(kind_of(&steps, "format"), Some(SymbolKind::Function));
    assert_eq!(kind_of(&steps, "Panel <template>"), Some(SymbolKind::VueTemplate));

    // A `ref` is state, not a symbol: its line is a block...
    assert!(!symbols(&steps).contains(&"query"));
    assert!(
        steps
            .iter()
            .any(|step| step.kind == StepKind::Hunk && step.diff.contains("+const query = ref('');"))
    );

    assert_eq!(depends_on(&steps, "Panel.props"), ["Props"]);
    assert_eq!(depends_on(&steps, "doubled"), ["Panel.props"]);
    assert_eq!(depends_on(&steps, "watch(query)"), ["{ items: list, add }"]);
    assert_eq!(depends_on(&steps, "watchEffect"), ["{ items: list, add }"]);
    assert_eq!(
        depends_on(&steps, "Panel <template>"),
        ["Panel.props", "Panel.emits", "cart", "doubled", "format"]
    );
}

#[laravel::test]
async fn a_composable_call_depends_on_the_composable_it_calls(_app: Application) {
    let composable = "export function useCart() {\n    return { items: [] };\n}\n";
    let component = "<script setup lang=\"ts\">\nimport { useCart } from '@/composables/cart';\n\nconst { items } = useCart();\n</script>\n\n<template>\n    <p>{{ items.length }}</p>\n</template>\n";
    let steps = added(&[("src/Cart.vue", component), ("src/composables/cart.ts", composable)]).await;

    assert_eq!(depends_on(&steps, "{ items }"), ["useCart"]);
    assert_eq!(depends_on(&steps, "Cart <template>"), ["{ items }"]);
    assert!(index_of(&steps, "useCart") < index_of(&steps, "{ items }"));
}

#[laravel::test]
async fn a_change_only_in_the_template_or_the_style_leaves_the_script_alone(_app: Application) {
    let after = CART_ITEM
        .replace("Remover</button>", "Tirar do carrinho</button>")
        .replace("display: flex;", "display: grid;");

    let steps = change(
        &[("src/components/CartItem.vue", CART_ITEM)],
        &[("src/components/CartItem.vue", &after)],
    )
    .await;

    assert_eq!(names(&steps), ["CartItem <template>", "src/components/CartItem.vue"]);
    assert_eq!(step(&steps, "CartItem <template>").change_type, ChangeType::Modified);
    assert!(
        step(&steps, "CartItem <template>")
            .diff
            .contains("+        <button @click=\"remove\">Tirar do carrinho</button>")
    );
    assert_eq!(steps[1].kind, StepKind::Hunk);
    assert!(steps[1].diff.contains("+    display: grid;"));
}

#[laravel::test]
async fn a_removed_component_gets_steps_for_what_it_had(_app: Application) {
    let git = GitRepository::new().await;
    git.commit_files("Before", &[("src/components/CartItem.vue", CART_ITEM)])
        .await;
    git.git(&["switch", "--create", "feature"]).await;
    git.git(&["rm", "--quiet", "src/components/CartItem.vue"]).await;
    git.git(&["commit", "--message", "Remove"]).await;

    let snapshot = Snapshot::take(git.root(), "main", "feature").await.expect("a snapshot");
    let files = CommitFiles::open(git.root(), &snapshot.base_ref, &snapshot.head_ref).expect("the commits");
    let steps = analyze(&snapshot.diff, &files);

    for name in [
        "CartItem.props",
        "CartItem.emits",
        "price",
        "remove",
        "CartItem <template>",
    ] {
        assert_eq!(step(&steps, name).change_type, ChangeType::Deleted, "{name}");
    }
}

#[laravel::test]
async fn a_javascript_script_is_read_too(_app: Application) {
    let component = "<script setup>\nimport { computed } from 'vue';\n\nconst props = defineProps({ count: Number });\nconst double = computed(() => props.count * 2);\n</script>\n\n<template>\n    <b>{{ double }} / {{ count }}</b>\n</template>\n";
    let steps = added(&[("src/Counter.vue", component)]).await;

    assert_eq!(symbols(&steps), ["Counter.props", "double", "Counter <template>"]);
    assert_eq!(depends_on(&steps, "Counter <template>"), ["Counter.props", "double"]);
}

#[laravel::test]
async fn the_options_api_stays_a_block(_app: Application) {
    let component = "<script>\nexport default {\n    props: { count: Number },\n    computed: {\n        double() {\n            return this.count * 2;\n        },\n    },\n};\n</script>\n\n<template>\n    <b>{{ double }}</b>\n</template>\n";
    let steps = added(&[("src/Counter.vue", component)]).await;

    assert_eq!(symbols(&steps), ["Counter <template>"]);
    assert!(steps[0].diff.contains("+export default {"));
}

#[laravel::test]
async fn typescript_reaches_a_component_through_an_index_file(_app: Application) {
    let page = "<script setup lang=\"ts\">\nimport { slugify } from '@/text';\n</script>\n\n<template>\n    <a :href=\"slugify(title)\">x</a>\n</template>\n";
    let text = "export function slugify(value: string): string {\n    return value;\n}\n";
    let steps = added(&[("src/pages/post/index.vue", page), ("src/text.ts", text)]).await;

    assert_eq!(depends_on(&steps, "post <template>"), ["slugify"]);
}
