<script setup lang="ts">
import { router, usePage } from '@inertiajs/vue3';
import { CornerDownLeft, Search } from '@lucide/vue';
import { computed, ref, useId, watch } from 'vue';

import BaseModal from '@/components/BaseModal.vue';
import KeyboardKey from '@/components/KeyboardKey.vue';
import { hasModifier } from '@/composables/useShortcuts';
import { type Destination, destinations, isCurrent, paletteDestinations } from '@/navigation';
import { search } from '@/search';

const open = defineModel<boolean>('open', { required: true });

const page = usePage();
const query = ref('');
const activeIndex = ref(0);
const listId = useId();

const results = computed(() =>
    search([...destinations, ...paletteDestinations], query.value, (destination) => destination.label),
);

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
                class="flex h-9 cursor-pointer items-center gap-3 rounded-md px-3 transition-colors duration-100 active:bg-selected"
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
