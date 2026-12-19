<script setup lang="ts">
import { LoaderCircle, TriangleAlert } from '@lucide/vue';

import EmptyState from '@/components/EmptyState.vue';
import type { ChangeType, RoundStatus, Step, SymbolKind } from '@/types/models';

defineProps<{
    status: RoundStatus;
    steps: Step[];
}>();

const symbols: Record<SymbolKind, string> = {
    function: 'Função',
    method: 'Método',
    struct: 'Struct',
    enum: 'Enum',
    trait: 'Trait',
    impl: 'Impl',
    module: 'Módulo',
};

const changes: Record<ChangeType, { label: string; class: string }> = {
    added: { label: 'Novo', class: 'border-success/40 text-success' },
    modified: { label: 'Alterado', class: 'border-border-strong text-fg-muted' },
    deleted: { label: 'Removido', class: 'border-danger/40 text-danger' },
    renamed: { label: 'Renomeado', class: 'border-accent/40 text-accent' },
};

function kindLabel(step: Step): string {
    if (step.kind === 'generated') {
        return 'Gerado';
    }

    return step.symbol_kind ? symbols[step.symbol_kind] : 'Bloco';
}

function plural(count: number, singular: string, plural: string): string {
    return `${count} ${count === 1 ? singular : plural}`;
}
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
            class="flex items-center gap-4 px-5 py-3.5"
            :class="{ 'text-fg-muted': step.kind === 'generated' }"
        >
            <span class="w-8 shrink-0 text-right font-mono text-code text-fg-muted tabular-nums">
                {{ step.position }}
            </span>
            <span class="w-20 shrink-0 rounded-md border border-border px-2 py-0.5 text-center text-sm text-fg-muted">
                {{ kindLabel(step) }}
            </span>
            <span class="flex min-w-0 flex-1 flex-col gap-0.5">
                <span v-if="step.symbol_name" class="font-mono text-code font-medium break-all text-fg">
                    {{ step.symbol_name }}
                </span>
                <span class="font-mono text-code break-all text-fg-muted">{{ step.file_path }}</span>
            </span>
            <span
                class="w-24 shrink-0 rounded-md border px-2 py-0.5 text-center text-sm font-medium"
                :class="changes[step.change_type].class"
            >
                {{ changes[step.change_type].label }}
            </span>
            <span class="w-24 shrink-0 text-right text-fg-muted tabular-nums">
                {{ plural(step.lines_changed, 'linha', 'linhas') }}
            </span>
        </li>
    </ol>
</template>
