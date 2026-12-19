<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { nextTick, watch } from 'vue';

import { decisions } from '@/decisions';
import type { Step } from '@/types/models';

const props = defineProps<{
    reviewId: number;
    steps: Step[];
    currentId: number;
}>();

function kindLabel(step: Step): string {
    if (step.kind === 'generated') {
        return 'Gerado';
    }

    return step.symbol_name ?? 'Bloco';
}

// A click picks something already in view, so the list must stay exactly where it is; only the keyboard
// and a freshly loaded page bring the current step into view...
let clicked = false;

function rememberClick(event: MouseEvent): void {
    // A click with a modifier opens another tab instead of navigating...
    clicked = !(event.ctrlKey || event.metaKey || event.shiftKey || event.altKey);
}

watch(
    () => props.currentId,
    async () => {
        if (clicked) {
            clicked = false;

            return;
        }

        await nextTick();
        document.querySelector('[data-current-step]')?.scrollIntoView({ block: 'nearest' });
    },
    { immediate: true, flush: 'post' },
);
</script>

<template>
    <ol class="flex flex-col">
        <li v-for="step in steps" :key="step.id">
            <Link
                :href="`/reviews/${reviewId}/steps/${step.id}`"
                preserve-scroll
                preserve-state
                @click="rememberClick"
                class="flex items-start gap-3 border-l-[3px] px-3 py-2.5 transition-colors duration-100 hover:bg-selected/60 active:bg-selected focus-visible:-outline-offset-2"
                :class="step.id === currentId ? 'border-l-accent bg-selected' : 'border-l-transparent'"
                :aria-current="step.id === currentId ? 'step' : undefined"
                :data-current-step="step.id === currentId ? '' : undefined"
            >
                <span class="w-6 shrink-0 pt-px text-right font-mono text-code text-fg-muted tabular-nums">
                    {{ step.position }}
                </span>
                <span class="flex min-w-0 flex-1 flex-col">
                    <span
                        class="font-mono text-code break-all"
                        :class="step.kind === 'generated' ? 'text-fg-muted' : 'font-medium text-fg'"
                    >
                        {{ kindLabel(step) }}
                    </span>
                    <span class="font-mono text-code break-all text-fg-muted">{{ step.file_path }}</span>
                </span>
                <span class="flex shrink-0 pt-0.5" :class="decisions[step.decision].text">
                    <component :is="decisions[step.decision].icon" aria-hidden="true" />
                    <span class="sr-only">{{ decisions[step.decision].label }}</span>
                </span>
            </Link>
        </li>
    </ol>
</template>
