<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { LoaderCircle, TriangleAlert } from '@lucide/vue';

import EmptyState from '@/components/EmptyState.vue';
import { decisions } from '@/decisions';
import { changeTypes, kindLabel, plural } from '@/steps';
import type { RoundStatus, Step } from '@/types/models';

defineProps<{
    reviewId: number;
    status: RoundStatus;
    steps: Step[];
}>();
</script>

<template>
    <div
        v-if="status === 'analyzing'"
        role="status"
        class="flex items-center gap-3 rounded-xl border border-border bg-raised px-5 py-6 text-fg-muted"
    >
        <LoaderCircle class="motion-safe:animate-spin" aria-hidden="true" />
        Analisando a mudança e montando o roteiro…
    </div>

    <div
        v-else-if="status === 'failed'"
        role="alert"
        class="flex gap-3 rounded-xl border border-warning/40 bg-warning-soft px-5 py-4"
    >
        <TriangleAlert class="mt-0.5 shrink-0 text-warning" aria-hidden="true" />
        <div class="flex flex-col gap-1">
            <p class="font-medium text-fg">Não foi possível analisar esta mudança.</p>
            <p class="text-fg-muted">
                O repositório pode ter sido movido ou apagado. Confira a pasta e abra uma nova revisão.
            </p>
        </div>
    </div>

    <EmptyState v-else-if="steps.length === 0" title="Nenhum passo na revisão" />

    <ol v-else class="divide-y divide-border overflow-hidden rounded-xl border border-border bg-raised">
        <li
            v-for="step in steps"
            :key="step.id"
            class="border-l-[3px] transition-colors motion-reduce:transition-none focus-within:bg-selected"
            :class="[changeTypes[step.change_type].row, { 'text-fg-muted': step.kind === 'generated' }]"
        >
            <Link
                :href="`/reviews/${reviewId}/steps/${step.id}`"
                class="flex items-center gap-4 py-3.5 pr-5 pl-[17px] active:bg-selected/60 focus-visible:-outline-offset-2"
            >
                <span class="w-8 shrink-0 text-right font-mono text-code text-fg-muted tabular-nums">
                    {{ step.position }}
                </span>
                <span
                    class="inline-flex w-28 shrink-0 items-center justify-center gap-1.5 rounded-md border px-2 py-0.5 text-sm font-medium"
                    :class="changeTypes[step.change_type].badge"
                >
                    <component :is="changeTypes[step.change_type].icon" class="size-4 shrink-0" aria-hidden="true" />
                    {{ changeTypes[step.change_type].label }}
                </span>
                <span class="flex min-w-0 flex-1 flex-col gap-0.5">
                    <span v-if="step.symbol_name" class="font-mono text-code font-medium break-all text-fg">
                        {{ step.symbol_name }}
                    </span>
                    <span class="font-mono text-code break-all text-fg-muted">{{ step.file_path }}</span>
                </span>
                <span
                    class="w-20 shrink-0 rounded-md border border-border px-2 py-0.5 text-center text-sm text-fg-muted"
                >
                    {{ kindLabel(step) }}
                </span>
                <span class="w-24 shrink-0 text-right text-fg-muted tabular-nums">
                    {{ plural(step.lines_changed, 'linha', 'linhas') }}
                </span>
                <span class="flex w-32 shrink-0 items-center gap-1.5" :class="decisions[step.decision].text">
                    <component :is="decisions[step.decision].icon" aria-hidden="true" />
                    {{ decisions[step.decision].label }}
                </span>
            </Link>
        </li>
    </ol>
</template>
