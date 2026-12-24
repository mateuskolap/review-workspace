import { Head, router } from '@inertiajs/react';
import { FolderGit2, GitBranch, ListChecks, Plus, SearchX } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import BaseButton from '@/components/BaseButton';
import BaseInput from '@/components/BaseInput';
import DeleteReviewDialog from '@/components/DeleteReviewDialog';
import EmptyState from '@/components/EmptyState';
import { GroupedList } from '@/components/GroupedList';
import PageHeader from '@/components/PageHeader';
import ReviewHistory from '@/components/ReviewHistory';
import Spinner from '@/components/Spinner';
import { useReloadWhile } from '@/hooks/useReloadWhile';
import { useReviewDialog } from '@/hooks/useReviewDialog';
import { useShortcuts } from '@/hooks/useShortcuts';
import { plural } from '@/steps';
import type { HistoryEntry, Repository, Review } from '@/types/models';

interface Props {
    repository: Repository;
    /** The newest first; with a search, only the reviews that have the text. */
    entries: HistoryEntry[];
    query: string | null;
}

/** How long the typing has to stop before the search goes out, in milliseconds. */
const SEARCH_DELAY = 250;

const sections = [
    { status: 'open' as const, title: 'Abertas' },
    { status: 'completed' as const, title: 'Concluídas' },
];

/** The repository's reviews, each with its history, and a search through their requests and chats. */
export default function Show({ repository, entries, query }: Props) {
    const openReviewDialog = useReviewDialog();
    const [text, setText] = useState(query ?? '');
    const [isSearching, setSearching] = useState(false);
    const field = useRef<HTMLDivElement>(null);
    const [deleting, setDeleting] = useState<Review | null>(null);
    const [isDeleteOpen, setDeleteOpen] = useState(false);
    const typed = text.trim();

    useReloadWhile(
        entries.some((entry) => entry.rounds.at(-1)?.status === 'analyzing'),
        ['entries'],
    );

    useEffect(() => {
        if (typed === (query ?? '')) {
            return;
        }

        const timer = setTimeout(() => {
            router.get(`/repositories/${repository.id}`, typed ? { q: typed } : {}, {
                only: ['entries', 'query'],
                preserveState: true,
                preserveScroll: true,
                replace: true,
                onStart: () => setSearching(true),
                onFinish: () => setSearching(false),
            });
        }, SEARCH_DELAY);

        return () => clearTimeout(timer);
    }, [typed, query, repository.id]);

    useShortcuts([
        { key: 'n', description: 'Nova revisão', handler: () => openReviewDialog(repository.id) },
        { key: '/', description: 'Buscar nas revisões', handler: () => field.current?.querySelector('input')?.focus() },
    ]);

    function confirmDeletion(review: Review): void {
        setDeleting(review);
        setDeleteOpen(true);
    }

    const createButton = (
        <BaseButton variant="primary" icon={<Plus />} onClick={() => openReviewDialog(repository.id)}>
            Nova revisão
        </BaseButton>
    );
    const hasReviews = entries.length > 0 || query !== null;

    return (
        <>
            <Head title={repository.name} />

            <PageHeader
                title={repository.name}
                description="As revisões do repositório. Cada uma guarda as rodadas, as decisões, os pedidos e as conversas."
                meta={
                    <ul className="mt-1.5 flex flex-wrap items-center gap-x-6 gap-y-2 text-fg-muted">
                        <li className="flex min-w-0 items-center gap-2">
                            <FolderGit2 className="shrink-0 text-fg-subtle" aria-hidden="true" />
                            <span className="sr-only">Pasta:</span>
                            <span className="font-mono text-code break-all">{repository.path}</span>
                        </li>
                        <li className="flex items-center gap-2" title="Branch padrão">
                            <GitBranch className="shrink-0 text-fg-subtle" aria-hidden="true" />
                            <span className="sr-only">Branch padrão:</span>
                            <span className="font-mono text-code">{repository.default_branch}</span>
                        </li>
                    </ul>
                }
                actions={hasReviews && createButton}
            />

            <div className="mx-auto flex w-full max-w-5xl flex-col gap-6 px-8 py-8">
                {hasReviews ? (
                    <>
                        <div className="flex flex-col gap-2">
                            <div ref={field} role="search">
                                <BaseInput
                                    aria-label="Buscar nas revisões"
                                    placeholder="Buscar em pedidos, conversas e nomes das revisões"
                                    value={text}
                                    onChange={setText}
                                />
                            </div>
                            <p className="flex h-5 items-center gap-2 px-4 text-sm text-fg-muted" role="status">
                                {isSearching ? (
                                    <>
                                        <Spinner className="text-accent" />
                                        <span className="shimmer">Buscando…</span>
                                    </>
                                ) : query === null ? (
                                    plural(entries.length, 'revisão', 'revisões')
                                ) : (
                                    entries.length > 0 &&
                                    `${plural(entries.length, 'revisão', 'revisões')} com “${query}”`
                                )}
                            </p>
                        </div>

                        {entries.length > 0 ? (
                            sections.map(({ status, title }) => {
                                const reviews = entries.filter((entry) => entry.review.status === status);

                                return (
                                    reviews.length > 0 && (
                                        <section
                                            key={status}
                                            className="flex flex-col gap-3"
                                            aria-labelledby={`${status}-reviews`}
                                        >
                                            <h2
                                                id={`${status}-reviews`}
                                                className="flex items-baseline gap-2 px-[22px] font-medium text-fg"
                                            >
                                                {title}
                                                <span className="text-fg-muted tabular-nums">{reviews.length}</span>
                                            </h2>
                                            <GroupedList>
                                                {reviews.map((entry) => (
                                                    <ReviewHistory
                                                        key={entry.review.id}
                                                        entry={entry}
                                                        onDelete={confirmDeletion}
                                                    />
                                                ))}
                                            </GroupedList>
                                        </section>
                                    )
                                );
                            })
                        ) : (
                            <EmptyState
                                icon={SearchX}
                                title={`Nada encontrado para “${query}”`}
                                description="A busca olha o texto dos pedidos e das conversas, os passos em que os pedidos foram feitos e os nomes das revisões."
                            />
                        )}
                    </>
                ) : (
                    <EmptyState
                        icon={ListChecks}
                        title="Nenhuma revisão neste repositório"
                        description="Abra uma revisão para percorrer, passo a passo, o que uma branch ou um patch muda."
                    >
                        {createButton}
                    </EmptyState>
                )}

                <DeleteReviewDialog open={isDeleteOpen} onOpenChange={setDeleteOpen} review={deleting} />
            </div>
        </>
    );
}
