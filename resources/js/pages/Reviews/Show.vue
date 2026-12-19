<script setup lang="ts">
import { Head, usePoll } from '@inertiajs/vue3';
import { CalendarClock, ChevronRight, FolderGit2, GitCommitHorizontal, Layers, TriangleAlert } from '@lucide/vue';
import { computed, watch } from 'vue';

import BaseButton from '@/components/BaseButton.vue';
import PageHeader from '@/components/PageHeader.vue';
import ReviewScript from '@/components/ReviewScript.vue';
import { formatDateTime } from '@/format';
import type { FileChange, Review, ReviewRound, Step } from '@/types/models';

const props = defineProps<{
    review: Review;
    round: ReviewRound;
    files: FileChange[];
    steps: Step[];
}>();

// The analysis runs in the background; the page asks for the round until its script is ready...
const poll = usePoll(1500, { only: ['round', 'steps'] }, { autoStart: false });

watch(
    () => props.round.status,
    (status) => (status === 'analyzing' ? poll.start() : poll.stop()),
    { immediate: true },
);

const statuses: Record<FileChange['status'], { label: string; class: string }> = {
    added: { label: 'Novo', class: 'border-success/40 text-success' },
    modified: { label: 'Alterado', class: 'border-border-strong text-fg-muted' },
    deleted: { label: 'Removido', class: 'border-danger/40 text-danger' },
    renamed: { label: 'Renomeado', class: 'border-accent/40 text-accent' },
};

// Where the review goes on: the first step still waiting for a decision, or the start of the script...
const resume = computed(() => {
    const pending = props.steps.find((step) => step.decision === 'pending');
    const started = props.steps.some((step) => step.decision !== 'pending');

    return {
        step: pending ?? props.steps[0],
        label: started ? (pending ? 'Continuar a revisão' : 'Rever o roteiro') : 'Começar a revisão',
    };
});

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

const commitsHint = computed(
    () =>
        `De ${props.round.base_ref}, onde ${props.review.source.head} saiu de ${props.review.source.base},\naté ${props.round.head_ref}, a ponta de ${props.review.source.head} ao abrir a revisão.`,
);

function short(sha: string | null): string {
    return sha?.slice(0, 7) ?? '—';
}

function plural(count: number, singular: string, plural: string): string {
    return `${count} ${count === 1 ? singular : plural}`;
}

/** Splits a path into its folder, shown quieter, and the file name the eye looks for. */
function split(path: string): { folder: string; name: string } {
    const slash = path.lastIndexOf('/');

    return { folder: path.slice(0, slash + 1), name: path.slice(slash + 1) };
}
</script>

<template>
    <Head :title="title" />

    <PageHeader :title="title" :transition-name="`review-${review.id}`">
        <template #meta>
            <ul class="mt-1.5 flex flex-wrap items-center gap-x-6 gap-y-2 text-fg-muted">
                <li class="flex items-center gap-2" :title="review.repository?.path">
                    <FolderGit2 class="text-fg-subtle" aria-hidden="true" />
                    <span class="sr-only">Repositório:</span>
                    {{ review.repository?.name }}
                </li>
                <li class="flex items-center gap-2">
                    <Layers class="text-fg-subtle" aria-hidden="true" />
                    Rodada {{ round.number }}
                </li>
                <li class="flex items-center gap-2" :title="commitsHint">
                    <GitCommitHorizontal class="text-fg-subtle" aria-hidden="true" />
                    <span>
                        Commits
                        <span class="font-mono text-code text-fg">{{ short(round.base_ref) }}</span>
                        <span aria-hidden="true"> → </span>
                        <span class="sr-only">até</span>
                        <span class="font-mono text-code text-fg">{{ short(round.head_ref) }}</span>
                    </span>
                </li>
                <li class="flex items-center gap-2">
                    <CalendarClock class="text-fg-subtle" aria-hidden="true" />
                    <span>
                        Criada em <time :datetime="review.created_at">{{ formatDateTime(review.created_at) }}</time>
                    </span>
                </li>
            </ul>
        </template>
        <template #actions>
            <BaseButton
                v-if="round.status === 'in_review' && resume.step"
                variant="primary"
                :href="`/reviews/${review.id}/steps/${resume.step.id}`"
            >
                {{ resume.label }}
            </BaseButton>
            <span
                class="rounded-full border px-3 py-1 font-medium"
                :class="review.status === 'open' ? 'border-accent/40 text-accent' : 'border-border text-fg-muted'"
            >
                {{ review.status === 'open' ? 'Aberta' : 'Concluída' }}
            </span>
        </template>
    </PageHeader>

    <div class="mx-auto flex w-full max-w-5xl flex-col gap-10 px-8 py-8">
        <div
            v-if="round.uncommitted_files.length > 0"
            role="note"
            class="flex gap-3 rounded-xl border border-warning/40 bg-warning-soft px-5 py-4"
        >
            <TriangleAlert class="mt-0.5 shrink-0 text-warning" aria-hidden="true" />
            <div class="flex min-w-0 flex-1 flex-col gap-1">
                <p class="font-medium text-fg">{{ uncommittedWarning }}</p>
                <p class="text-fg-muted">Para incluí-las, faça o commit na branch e abra uma nova revisão.</p>
                <details class="group mt-2">
                    <summary
                        class="flex w-fit cursor-pointer list-none items-center gap-1 rounded-sm text-fg-muted hover:text-fg [&::-webkit-details-marker]:hidden"
                    >
                        <ChevronRight
                            class="spring-snappy transition-transform group-open:rotate-90"
                            aria-hidden="true"
                        />
                        <span class="group-open:hidden">Ver os arquivos</span>
                        <span class="hidden group-open:inline">Ocultar os arquivos</span>
                    </summary>
                    <ul class="mt-2 flex flex-col gap-1 pl-5">
                        <li v-for="path in round.uncommitted_files" :key="path" class="font-mono text-code break-all">
                            <span class="text-fg-muted">{{ split(path).folder }}</span>
                            <span class="text-fg">{{ split(path).name }}</span>
                        </li>
                    </ul>
                </details>
            </div>
        </div>

        <section aria-labelledby="changed-files">
            <details class="group">
                <summary
                    class="flex cursor-pointer list-none items-baseline gap-2 rounded-sm [&::-webkit-details-marker]:hidden"
                >
                    <ChevronRight
                        class="shrink-0 translate-y-1 text-fg-muted spring-snappy transition-transform group-open:rotate-90"
                        aria-hidden="true"
                    />
                    <div class="flex flex-1 flex-wrap items-baseline justify-between gap-x-6 gap-y-1">
                        <h2 id="changed-files" class="text-lg font-semibold text-fg">Arquivos alterados</h2>
                        <p class="flex items-baseline gap-4 text-fg-muted tabular-nums">
                            <span>{{ plural(files.length, 'arquivo', 'arquivos') }}</span>
                            <span class="font-mono text-code">
                                <span class="text-success">+{{ totals.additions }}</span>
                                <span class="ml-2 text-danger">−{{ totals.deletions }}</span>
                            </span>
                            <span class="sr-only">
                                {{ plural(totals.additions, 'linha adicionada', 'linhas adicionadas') }},
                                {{ plural(totals.deletions, 'linha removida', 'linhas removidas') }}
                            </span>
                        </p>
                    </div>
                </summary>
                <ul class="mt-4 divide-y divide-border overflow-hidden rounded-xl border border-border bg-raised">
                    <li v-for="file in files" :key="file.path" class="flex items-center gap-4 px-5 py-3.5">
                        <span
                            class="w-24 shrink-0 rounded-md border px-2 py-0.5 text-center text-sm font-medium"
                            :class="statuses[file.status].class"
                        >
                            {{ statuses[file.status].label }}
                        </span>
                        <span class="min-w-0 flex-1 font-mono text-code break-all">
                            <template v-if="file.old_path && file.old_path !== file.path">
                                <span class="text-fg-muted">{{ file.old_path }}</span>
                                <span class="text-fg-subtle" aria-hidden="true"> → </span>
                                <span class="sr-only">para</span>
                            </template>
                            <span class="text-fg-muted">{{ split(file.path).folder }}</span>
                            <span class="text-fg">{{ split(file.path).name }}</span>
                        </span>
                        <span v-if="file.binary" class="shrink-0 text-fg-muted">binário</span>
                        <span v-else-if="file.additions + file.deletions === 0" class="shrink-0 text-fg-muted">
                            sem alterações
                        </span>
                        <span v-else class="flex shrink-0 gap-2 font-mono text-code tabular-nums">
                            <span v-if="file.additions" class="text-success">+{{ file.additions }}</span>
                            <span v-if="file.deletions" class="text-danger">−{{ file.deletions }}</span>
                            <span class="sr-only">
                                {{ plural(file.additions, 'linha adicionada', 'linhas adicionadas') }},
                                {{ plural(file.deletions, 'linha removida', 'linhas removidas') }}
                            </span>
                        </span>
                    </li>
                </ul>
            </details>
        </section>

        <section class="flex flex-col gap-4" aria-labelledby="review-script">
            <div class="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-1">
                <h2 id="review-script" class="text-lg font-semibold text-fg">Roteiro de revisão</h2>
                <p v-if="round.status === 'in_review' && steps.length > 0" class="text-fg-muted tabular-nums">
                    {{ plural(steps.length, 'passo', 'passos') }}
                </p>
            </div>

            <ReviewScript :review-id="review.id" :status="round.status" :steps="steps" />
        </section>
    </div>
</template>
