<script setup lang="ts">
import { router, usePage } from '@inertiajs/vue3';
import { CornerDownLeft, Search } from '@lucide/vue';
import { computed, ref, useId, watch } from 'vue';

import BaseModal from '@/components/BaseModal.vue';
import KeyboardKey from '@/components/KeyboardKey.vue';
import { hasModifier } from '@/composables/useShortcuts';
import { type Destination, destinations, isCurrent } from '@/navigation';

const open = defineModel<boolean>('open', { required: true });

const page = usePage();
const query = ref('');
const activeIndex = ref(0);
const listId = useId();

const results = computed(() => search(query.value));

watch(open, (isOpen) => {
    if (isOpen) {
        query.value = '';
        activeIndex.value = 0;
    }
});

watch(query, () => (activeIndex.value = 0));

function onKeydown(event: KeyboardEvent): void {
    if (event.key === 'ArrowDown') {
        move(1);
    } else if (event.key === 'ArrowUp') {
        move(-1);
    } else if (event.key === 'Enter') {
        select(results.value[activeIndex.value]);
    } else if (hasModifier(event) && event.key.toLowerCase() === 'k') {
        open.value = false;
    } else {
        return;
    }

    event.preventDefault();
}

function move(step: number): void {
    const count = results.value.length;

    if (count > 0) {
        activeIndex.value = (activeIndex.value + step + count) % count;
    }
}

function select(destination: Destination | undefined): void {
    if (!destination) {
        return;
    }

    open.value = false;

    if (!isCurrent(destination.href, page.url)) {
        router.visit(destination.href);
    }
}

/** Ranks prefix matches first, then substrings, then letters in order ("rvs" finds "Revisões"), ignoring accents. */
function search(text: string): Destination[] {
    const needle = normalize(text.trim());

    if (!needle) {
        return destinations;
    }

    return destinations
        .map((destination) => ({ destination, score: score(normalize(destination.label), needle) }))
        .filter((result) => result.score > 0)
        .sort((a, b) => b.score - a.score)
        .map((result) => result.destination);
}

function score(label: string, needle: string): number {
    if (label.startsWith(needle)) {
        return 3;
    }

    if (label.includes(needle)) {
        return 2;
    }

    let matched = 0;

    for (const character of label) {
        if (character === needle[matched]) {
            matched++;
        }
    }

    return matched === needle.length ? 1 : 0;
}

function normalize(text: string): string {
    return text
        .normalize('NFD')
        .replace(/\p{Diacritic}/gu, '')
        .toLowerCase();
}
</script>

<template>
    <BaseModal v-model:open="open" title="Ir para uma página" placement="top" bare>
        <div class="flex items-center gap-3 border-b border-border px-4">
            <Search class="shrink-0 text-fg-subtle" />
            <input
                v-model="query"
                autofocus
                type="text"
                role="combobox"
                aria-label="Ir para uma página"
                aria-autocomplete="list"
                aria-expanded="true"
                :aria-controls="listId"
                :aria-activedescendant="results.length ? `${listId}-${activeIndex}` : undefined"
                placeholder="Ir para…"
                autocomplete="off"
                spellcheck="false"
                class="h-12 min-w-0 flex-1 bg-transparent text-lg text-fg outline-none placeholder:text-fg-subtle"
                @keydown="onKeydown"
            />
            <KeyboardKey>Esc</KeyboardKey>
        </div>

        <ul v-if="results.length" :id="listId" role="listbox" aria-label="Páginas" class="flex flex-col gap-0.5 p-2">
            <li
                v-for="(destination, index) in results"
                :id="`${listId}-${index}`"
                :key="destination.href"
                role="option"
                :aria-selected="index === activeIndex"
                class="flex h-9 cursor-pointer items-center gap-3 rounded-md px-3 transition-colors duration-100"
                :class="index === activeIndex ? 'bg-selected text-fg' : 'text-fg-muted'"
                @mousemove="activeIndex = index"
                @click="select(destination)"
            >
                <component :is="destination.icon" :class="index === activeIndex ? 'text-accent' : 'text-fg-subtle'" />
                <span class="flex-1">{{ destination.label }}</span>
                <span v-if="isCurrent(destination.href, page.url)" class="text-xs text-fg-subtle">Página atual</span>
                <CornerDownLeft v-if="index === activeIndex" class="size-3.5 text-fg-subtle" />
            </li>
        </ul>
        <p v-else class="px-4 py-10 text-center text-sm text-fg-muted">Nenhuma página encontrada.</p>

        <footer class="flex items-center gap-4 border-t border-border bg-surface px-4 py-2 text-xs text-fg-subtle">
            <span class="flex items-center gap-1.5">
                <KeyboardKey>↑</KeyboardKey>
                <KeyboardKey>↓</KeyboardKey>
                navegar
            </span>
            <span class="flex items-center gap-1.5">
                <KeyboardKey>Enter</KeyboardKey>
                abrir
            </span>
            <span class="flex items-center gap-1.5">
                <KeyboardKey>Esc</KeyboardKey>
                fechar
            </span>
        </footer>
    </BaseModal>
</template>
