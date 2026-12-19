<script setup lang="ts">
import { Head, Link, router } from '@inertiajs/vue3';
import { ChevronRight, CircleCheck, FolderGit2, GitBranch, ListChecks, Plus } from '@lucide/vue';
import { computed } from 'vue';

import BaseButton from '@/components/BaseButton.vue';
import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import { useShortcuts } from '@/composables/useShortcuts';
import { formatDateTime } from '@/format';
import type { Repository, Review, ReviewStatus } from '@/types/models';

const props = defineProps<{
    reviews: Review[];
    filter: ReviewStatus;
    open: number;
    completed: number;
}>();

interface Group {
    repository: Repository;
    reviews: Review[];
}

const tabs = computed(() => [
    { status: 'open', label: 'Abertas', count: props.open, href: '/reviews' },
    { status: 'completed', label: 'Concluídas', count: props.completed, href: '/reviews?status=completed' },
]);

/** The reviews under their repository, keeping the server's newest-first order inside each group. */
const groups = computed(() => {
    const byRepository = new Map<number, Group>();

    for (const review of props.reviews) {
        if (!review.repository) {
            continue;
        }

        const group = byRepository.get(review.repository_id) ?? { repository: review.repository, reviews: [] };
        group.reviews.push(review);
        byRepository.set(review.repository_id, group);
    }

    return [...byRepository.values()].sort((a, b) =>
        a.repository.name.localeCompare(b.repository.name, 'pt-BR', { sensitivity: 'base' }),
    );
});

useShortcuts([{ key: 'n', description: 'Nova revisão', handler: () => router.visit('/reviews/create') }]);
</script>

<template>
    <Head title="Revisões" />

    <PageHeader
        title="Revisões"
        description="As revisões abertas e concluídas, por repositório."
        transition-name="title-reviews"
    >
        <template #actions>
            <BaseButton href="/reviews/create" variant="primary">
                <Plus />
                Nova revisão
            </BaseButton>
        </template>
    </PageHeader>

    <div class="mx-auto flex w-full max-w-5xl flex-col gap-6 px-8 py-8">
        <nav aria-label="Situação das revisões" class="flex w-fit rounded-lg border border-border bg-canvas p-0.5">
            <Link
                v-for="tab in tabs"
                :key="tab.status"
                :href="tab.href"
                :aria-current="tab.status === filter ? 'page' : undefined"
                class="press flex h-8 items-center gap-2 rounded-md px-3 text-sm text-fg-muted [--press-scale:0.97] hover:text-fg aria-[current=page]:bg-raised aria-[current=page]:text-fg aria-[current=page]:shadow-md"
            >
                {{ tab.label }}
                <span class="rounded-full bg-selected px-1.5 text-xs text-fg-muted tabular-nums">{{ tab.count }}</span>
            </Link>
        </nav>

        <template v-if="groups.length === 0">
            <EmptyState
                v-if="filter === 'open'"
                :icon="ListChecks"
                title="Nenhuma revisão aberta"
                description="Abra uma revisão para percorrer, passo a passo, o que uma branch mudou em relação à base."
            >
                <BaseButton href="/reviews/create" variant="primary">
                    <Plus />
                    Nova revisão
                </BaseButton>
            </EmptyState>
            <EmptyState
                v-else
                :icon="CircleCheck"
                title="Nenhuma revisão concluída"
                description="As revisões que você concluir aparecem aqui."
            />
        </template>

        <section
            v-for="group in groups"
            :key="group.repository.id"
            class="flex flex-col gap-3"
            :aria-labelledby="`repository-${group.repository.id}`"
        >
            <h2
                :id="`repository-${group.repository.id}`"
                class="flex min-w-0 items-center gap-2"
                :title="group.repository.path"
            >
                <FolderGit2 class="shrink-0 text-fg-subtle" aria-hidden="true" />
                <span class="truncate font-medium text-fg">{{ group.repository.name }}</span>
            </h2>

            <ul class="divide-y divide-border overflow-hidden rounded-xl border border-border bg-raised">
                <li v-for="review in group.reviews" :key="review.id">
                    <Link
                        :href="`/reviews/${review.id}`"
                        view-transition
                        class="group flex items-center gap-4 px-5 py-3.5 transition-colors duration-100 hover:bg-selected/60 active:bg-selected focus-visible:-outline-offset-2"
                    >
                        <GitBranch class="shrink-0 text-fg-subtle" />
                        <span
                            class="flex min-w-0 flex-1 items-center gap-2 font-mono text-code text-fg"
                            :style="{ viewTransitionName: `review-${review.id}` }"
                        >
                            <span class="truncate" :title="review.source.head">{{ review.source.head }}</span>
                            <span class="shrink-0 text-fg-subtle" aria-hidden="true">→</span>
                            <span class="sr-only">contra</span>
                            <span class="truncate" :title="review.source.base">{{ review.source.base }}</span>
                        </span>
                        <span v-if="review.rounds_count" class="hidden shrink-0 text-fg-muted sm:block">
                            Rodada {{ review.rounds_count }}
                        </span>
                        <time :datetime="review.created_at" class="shrink-0 text-fg-muted tabular-nums">
                            {{ formatDateTime(review.created_at) }}
                        </time>
                        <ChevronRight
                            class="spring-snappy shrink-0 text-fg-subtle transition-transform group-hover:translate-x-0.5"
                        />
                    </Link>
                </li>
            </ul>
        </section>
    </div>
</template>
