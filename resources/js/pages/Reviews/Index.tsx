import { Head, Link, router } from '@inertiajs/react';
import { ChevronRight, CircleCheck, FolderGit2, GitBranch, ListChecks, Plus } from 'lucide-react';

import BaseButton from '@/components/BaseButton';
import EmptyState from '@/components/EmptyState';
import PageHeader from '@/components/PageHeader';
import { formatDateTime } from '@/format';
import { useShortcuts } from '@/hooks/useShortcuts';
import type { Repository, Review, ReviewStatus } from '@/types/models';

interface Props {
    reviews: Review[];
    filter: ReviewStatus;
    open: number;
    completed: number;
}

interface Group {
    repository: Repository;
    reviews: Review[];
}

/** The reviews under their repository, keeping the server's newest-first order inside each group. */
function groupByRepository(reviews: Review[]): Group[] {
    const byRepository = new Map<number, Group>();

    for (const review of reviews) {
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
}

export default function Index({ reviews, filter, open, completed }: Props) {
    const tabs = [
        { status: 'open', label: 'Abertas', count: open, href: '/reviews' },
        { status: 'completed', label: 'Concluídas', count: completed, href: '/reviews?status=completed' },
    ];
    const groups = groupByRepository(reviews);

    useShortcuts([{ key: 'n', description: 'Nova revisão', handler: () => router.visit('/reviews/create') }]);

    const createButton = (
        <BaseButton href="/reviews/create" variant="primary">
            <Plus />
            Nova revisão
        </BaseButton>
    );

    return (
        <>
            <Head title="Revisões" />

            <PageHeader
                title="Revisões"
                description="As revisões abertas e concluídas, por repositório."
                actions={createButton}
            />

            <div className="mx-auto flex w-full max-w-5xl flex-col gap-6 px-8 py-8">
                <nav
                    aria-label="Situação das revisões"
                    className="flex w-fit rounded-lg border border-border bg-canvas p-0.5"
                >
                    {tabs.map((tab) => (
                        <Link
                            key={tab.status}
                            href={tab.href}
                            aria-current={tab.status === filter ? 'page' : undefined}
                            className="flex h-8 items-center gap-2 rounded-md px-3 text-sm text-fg-muted transition-colors duration-150 hover:text-fg aria-[current=page]:bg-raised aria-[current=page]:text-fg aria-[current=page]:shadow-sm aria-[current=page]:ring-1 aria-[current=page]:ring-border-strong"
                        >
                            {tab.label}
                            <span className="rounded-full bg-selected px-1.5 text-xs text-fg-muted tabular-nums">
                                {tab.count}
                            </span>
                        </Link>
                    ))}
                </nav>

                {groups.length === 0 &&
                    (filter === 'open' ? (
                        <EmptyState
                            icon={ListChecks}
                            title="Nenhuma revisão aberta"
                            description="Abra uma revisão para percorrer, passo a passo, o que uma branch mudou em relação à base."
                        >
                            {createButton}
                        </EmptyState>
                    ) : (
                        <EmptyState
                            icon={CircleCheck}
                            title="Nenhuma revisão concluída"
                            description="As revisões que você concluir aparecem aqui."
                        />
                    ))}

                {groups.map((group) => (
                    <section
                        key={group.repository.id}
                        className="flex flex-col gap-3"
                        aria-labelledby={`repository-${group.repository.id}`}
                    >
                        <h2
                            id={`repository-${group.repository.id}`}
                            className="flex min-w-0 items-center gap-2"
                            title={group.repository.path}
                        >
                            <FolderGit2 className="shrink-0 text-fg-subtle" aria-hidden="true" />
                            <span className="truncate font-medium text-fg">{group.repository.name}</span>
                        </h2>

                        <ul className="divide-y divide-border overflow-hidden rounded-xl border border-border bg-raised">
                            {group.reviews.map((review) => (
                                <li key={review.id}>
                                    <Link
                                        href={`/reviews/${review.id}`}
                                        className="group flex items-center gap-4 px-5 py-3.5 transition-colors duration-150 hover:bg-selected/60 focus-visible:-outline-offset-2"
                                    >
                                        <GitBranch className="shrink-0 text-fg-subtle" />
                                        <span className="flex min-w-0 flex-1 items-center gap-2 font-mono text-code text-fg">
                                            <span className="truncate" title={review.source.head}>
                                                {review.source.head}
                                            </span>
                                            <span className="shrink-0 text-fg-subtle" aria-hidden="true">
                                                →
                                            </span>
                                            <span className="sr-only">contra</span>
                                            <span className="truncate" title={review.source.base}>
                                                {review.source.base}
                                            </span>
                                        </span>
                                        {!!review.rounds_count && (
                                            <span className="hidden shrink-0 text-fg-muted sm:block">
                                                Rodada {review.rounds_count}
                                            </span>
                                        )}
                                        <time
                                            dateTime={review.created_at}
                                            className="shrink-0 text-fg-muted tabular-nums"
                                        >
                                            {formatDateTime(review.created_at)}
                                        </time>
                                        <ChevronRight className="shrink-0 text-fg-subtle transition-transform duration-150 group-hover:translate-x-0.5" />
                                    </Link>
                                </li>
                            ))}
                        </ul>
                    </section>
                ))}
            </div>
        </>
    );
}
