<script setup lang="ts">
import { Check, ChevronDown, Search } from '@lucide/vue';
import { computed, nextTick, ref, useId, watch } from 'vue';

import { search } from '@/search';

defineOptions({ inheritAttrs: false });

const props = withDefaults(
    defineProps<{
        options: string[];
        placeholder: string;
        /** Submits the value with a native form post, through a hidden input. */
        name?: string;
        disabled?: boolean;
        searchPlaceholder?: string;
    }>(),
    { name: undefined, disabled: false, searchPlaceholder: 'Buscar…' },
);

defineSlots<{
    option?: (props: { option: string }) => unknown;
}>();

const model = defineModel<string>({ required: true });

const open = ref(false);
const query = ref('');
const activeIndex = ref(0);
const trigger = ref<HTMLButtonElement>();
const searchInput = ref<HTMLInputElement>();
const popover = ref<HTMLDivElement>();
const list = ref<HTMLUListElement>();
const listId = useId();

const results = computed(() => search(props.options, query.value, (option) => option));

watch(query, () => (activeIndex.value = 0));

watch([activeIndex, results], scrollToActive, { flush: 'post' });

async function show(initialQuery = ''): Promise<void> {
    if (props.disabled) {
        return;
    }

    query.value = initialQuery;
    open.value = true;
    await nextTick();
    activeIndex.value = Math.max(results.value.indexOf(model.value), 0);
    searchInput.value?.focus();
    scrollToActive();
}

function close(returnFocus = false): void {
    open.value = false;

    if (returnFocus) {
        trigger.value?.focus();
    }
}

function choose(option: string | undefined): void {
    if (option !== undefined) {
        model.value = option;
    }

    close(true);
}

function move(step: number): void {
    const count = results.value.length;

    if (count > 0) {
        activeIndex.value = (activeIndex.value + step + count) % count;
    }
}

function onTriggerKeydown(event: KeyboardEvent): void {
    if (['Enter', ' ', 'ArrowDown', 'ArrowUp'].includes(event.key)) {
        void show();
    } else if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
        void show(event.key);
    } else {
        return;
    }

    event.preventDefault();
}

function onSearchKeydown(event: KeyboardEvent): void {
    if (event.key === 'ArrowDown') {
        move(1);
    } else if (event.key === 'ArrowUp') {
        move(-1);
    } else if (event.key === 'Enter') {
        choose(results.value[activeIndex.value]);
    } else if (event.key === 'Escape') {
        // Stops a surrounding dialog from closing along with the list.
        event.stopPropagation();
        close(true);
    } else {
        return;
    }

    event.preventDefault();
}

/** Closes when focus leaves the open list, whether by Tab, Shift+Tab or a click outside. */
function onFocusout(event: FocusEvent): void {
    if (open.value && !popover.value?.contains(event.relatedTarget as Node | null)) {
        close();
    }
}

function scrollToActive(): void {
    list.value?.querySelector(`#${CSS.escape(optionId(activeIndex.value))}`)?.scrollIntoView({ block: 'nearest' });
}

function optionId(index: number): string {
    return `${listId}-${index}`;
}
</script>

<template>
    <div class="relative" @focusout="onFocusout">
        <button
            ref="trigger"
            v-bind="$attrs"
            type="button"
            role="combobox"
            aria-haspopup="listbox"
            :aria-expanded="open"
            :aria-controls="open ? listId : undefined"
            :disabled="disabled"
            class="flex h-9 w-full items-center rounded-md border border-border-strong bg-canvas pr-9 pl-3 text-left text-fg transition-colors duration-100 hover:border-fg-subtle aria-invalid:border-danger disabled:opacity-60 disabled:hover:border-border-strong"
            @mousedown="open && $event.preventDefault()"
            @click="open ? close(true) : show()"
            @keydown="onTriggerKeydown"
        >
            <span v-if="model !== ''" class="truncate">{{ model }}</span>
            <span v-else class="truncate font-sans text-base text-fg-subtle">{{ placeholder }}</span>
        </button>
        <ChevronDown
            class="pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 text-fg-subtle transition-transform spring-snappy"
            :class="{ 'rotate-180': open }"
            aria-hidden="true"
        />
        <input v-if="name" type="hidden" :name="name" :value="model" />

        <div
            v-if="open"
            ref="popover"
            class="material absolute top-full left-0 z-20 mt-1 flex w-full origin-top animate-pop-in flex-col overflow-hidden rounded-lg border border-border/60 shadow-lg"
        >
            <div class="flex items-center gap-2 border-b border-border px-3">
                <Search class="shrink-0 text-fg-subtle" aria-hidden="true" />
                <input
                    ref="searchInput"
                    v-model="query"
                    type="text"
                    role="combobox"
                    aria-autocomplete="list"
                    aria-expanded="true"
                    :aria-label="searchPlaceholder"
                    :aria-controls="listId"
                    :aria-activedescendant="results.length ? optionId(activeIndex) : undefined"
                    :placeholder="searchPlaceholder"
                    autocomplete="off"
                    spellcheck="false"
                    class="h-9 min-w-0 flex-1 bg-transparent text-fg outline-none placeholder:text-fg-subtle"
                    @keydown="onSearchKeydown"
                />
            </div>

            <!-- mousedown would move focus off the search field and close the list before the click lands. -->
            <ul
                v-show="results.length"
                :id="listId"
                ref="list"
                role="listbox"
                tabindex="-1"
                class="flex max-h-60 flex-col gap-0.5 overflow-y-auto p-1"
                @mousedown.prevent
            >
                <li
                    v-for="(option, index) in results"
                    :id="optionId(index)"
                    :key="option"
                    role="option"
                    :aria-selected="option === model"
                    class="flex min-h-8 cursor-pointer items-center gap-2 rounded-md px-2 py-1 transition-colors duration-100 active:bg-selected"
                    :class="index === activeIndex ? 'bg-selected text-fg' : 'text-fg-muted'"
                    @mousemove="activeIndex = index"
                    @click="choose(option)"
                >
                    <span class="min-w-0 flex-1 truncate">
                        <slot name="option" :option="option">{{ option }}</slot>
                    </span>
                    <Check v-if="option === model" class="shrink-0 text-accent" aria-hidden="true" />
                </li>
            </ul>
            <p v-if="!results.length" class="px-3 py-6 text-center text-sm text-fg-muted" @mousedown.prevent>
                Nenhum resultado
            </p>
        </div>
    </div>
</template>
