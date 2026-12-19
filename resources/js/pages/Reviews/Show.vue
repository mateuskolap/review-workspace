<script setup lang="ts">
import { Head } from '@inertiajs/vue3';
import { FileMinus, FilePen, FilePlus, FileSymlink, TriangleAlert } from '@lucide/vue';
import { type Component, computed } from 'vue';

import PageHeader from '@/components/PageHeader.vue';
import { formatDateTime } from '@/format';
import type { FileChange, Review, ReviewRound } from '@/types/models';

const props = defineProps<{
    review: Review;
    round: ReviewRound;
    files: FileChange[];
}>();

const statuses: Record<FileChange['status'], { label: string; icon: Component; class: string }> = {
    added: { label: 'Adicionado', icon: FilePlus, class: 'text-success' },
    modified: { label: 'Modificado', icon: FilePen, class: 'text-fg-subtle' },
    deleted: { label: 'Removido', icon: FileMinus, class: 'text-danger' },
    renamed: { label: 'Renomeado', icon: FileSymlink, class: 'text-accent' },
};

const title = computed(() => `${props.review.source.head} → ${props.review.source.base}`);

const totals = computed(() => ({
    additions: props.files.reduce((sum, file) => sum + file.additions, 0),
    deletions: props.files.reduce((sum, file) => sum + file.deletions, 0),
}));

const uncommittedWarning = computed(() => {
    const count = props.round.uncommitted_files.length;

    return count === 1
        ? '1 arquivo com alterações não commitadas não faz parte desta revisão.'
        : `${count} arquivos com alterações não commitadas não fazem parte desta revisão.`;
});

function short(sha: string | null): string {
    return sha?.slice(0, 7) ?? '—';
}

function plural(count: number, singular: string, plural: string): string {
    return `${count} ${count === 1 ? singular : plural}`;
}
</script>

<template>
    <Head :title="title" />

    <PageHeader :title="title" :description="`Revisão do repositório ${review.repository?.name}.`">
        <template #actions>
            <span
                class="rounded-full border border-border px-2.5 py-0.5 text-sm"
                :class="review.status === 'open' ? 'text-accent' : 'text-fg-muted'"
            >
                {{ review.status === 'open' ? 'Aberta' : 'Concluída' }}
            </span>
        </template>
    </PageHeader>

    <div class="mx-auto flex w-full max-w-5xl flex-col gap-8 px-8 py-8">
        <dl class="grid gap-x-8 gap-y-5 rounded-xl border border-border bg-raised p-5 sm:grid-cols-2 lg:grid-cols-3">
            <div class="flex min-w-0 flex-col gap-1">
                <dt class="text-sm text-fg-subtle">Repositório</dt>
                <dd class="flex min-w-0 flex-col">
                    <span class="truncate font-medium text-fg">{{ review.repository?.name }}</span>
                    <span class="truncate font-mono text-sm text-fg-muted" :title="review.repository?.path">
                        {{ review.repository?.path }}
                    </span>
                </dd>
            </div>
            <div class="flex flex-col gap-1">
                <dt class="text-sm text-fg-subtle">Rodada</dt>
                <dd class="text-fg tabular-nums">{{ round.number }}</dd>
            </div>
            <div class="flex flex-col gap-1">
                <dt class="text-sm text-fg-subtle">Criada em</dt>
                <dd class="text-fg tabular-nums">
                    <time :datetime="review.created_at">{{ formatDateTime(review.created_at) }}</time>
                </dd>
            </div>
            <div class="flex min-w-0 flex-col gap-1">
                <dt class="text-sm text-fg-subtle">Branch de origem</dt>
                <dd class="flex min-w-0 flex-col">
                    <span class="truncate font-mono text-code text-fg" :title="review.source.head">
                        {{ review.source.head }}
                    </span>
                    <span class="font-mono text-sm text-fg-muted" :title="round.head_ref ?? undefined">
                        commit {{ short(round.head_ref) }}
                    </span>
                </dd>
            </div>
            <div class="flex min-w-0 flex-col gap-1">
                <dt class="text-sm text-fg-subtle">Base</dt>
                <dd class="truncate font-mono text-code text-fg" :title="review.source.base">
                    {{ review.source.base }}
                </dd>
            </div>
            <div class="flex flex-col gap-1">
                <dt class="text-sm text-fg-subtle">Ponto de partida (merge base)</dt>
                <dd class="font-mono text-code text-fg" :title="round.base_ref ?? undefined">
                    {{ short(round.base_ref) }}
                </dd>
            </div>
        </dl>

        <div
            v-if="round.uncommitted_files.length > 0"
            role="note"
            class="flex gap-3 rounded-xl border border-warning/40 bg-warning-soft p-4"
        >
            <TriangleAlert class="mt-0.5 shrink-0 text-warning" aria-hidden="true" />
            <div class="flex min-w-0 flex-1 flex-col gap-2">
                <p class="text-fg">{{ uncommittedWarning }}</p>
                <details class="group">
                    <summary class="w-fit cursor-pointer rounded-sm text-sm text-fg-muted hover:text-fg">
                        <span class="group-open:hidden">Ver arquivos</span>
                        <span class="hidden group-open:inline">Ocultar arquivos</span>
                    </summary>
                    <ul class="mt-2 flex flex-col gap-0.5">
                        <li
                            v-for="path in round.uncommitted_files"
                            :key="path"
                            class="font-mono text-sm break-all text-fg-muted"
                        >
                            {{ path }}
                        </li>
                    </ul>
                </details>
            </div>
        </div>

        <section class="flex flex-col gap-3" aria-labelledby="changed-files">
            <div class="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
                <h2 id="changed-files" class="font-semibold text-fg">
                    Arquivos alterados
                    <span class="font-normal text-fg-muted tabular-nums">{{ files.length }}</span>
                </h2>
                <p class="font-mono text-sm tabular-nums">
                    <span class="text-success">+{{ totals.additions }}</span>
                    <span class="ml-2 text-danger">−{{ totals.deletions }}</span>
                    <span class="sr-only">
                        {{ plural(totals.additions, 'linha adicionada', 'linhas adicionadas') }},
                        {{ plural(totals.deletions, 'linha removida', 'linhas removidas') }}
                    </span>
                </p>
            </div>

            <ul class="divide-y divide-border overflow-hidden rounded-xl border border-border bg-raised">
                <li v-for="file in files" :key="file.path" class="flex items-center gap-3 px-5 py-2.5">
                    <span class="shrink-0" :class="statuses[file.status].class" :title="statuses[file.status].label">
                        <component :is="statuses[file.status].icon" aria-hidden="true" />
                        <span class="sr-only">{{ statuses[file.status].label }}:</span>
                    </span>
                    <span class="min-w-0 flex-1 font-mono text-code break-all text-fg">
                        <template v-if="file.old_path && file.old_path !== file.path">
                            <span class="text-fg-muted">{{ file.old_path }}</span>
                            <span class="text-fg-subtle" aria-hidden="true"> → </span>
                            <span class="sr-only">para</span>
                        </template>
                        {{ file.path }}
                    </span>
                    <span v-if="file.binary" class="shrink-0 text-sm text-fg-subtle">binário</span>
                    <span v-else class="shrink-0 font-mono text-sm tabular-nums">
                        <span class="text-success">+{{ file.additions }}</span>
                        <span class="ml-2 text-danger">−{{ file.deletions }}</span>
                    </span>
                </li>
            </ul>

            <p class="text-sm text-fg-subtle">O roteiro de revisão por passos aparece aqui em breve.</p>
        </section>
    </div>
</template>
