import { Head, Link, router } from '@inertiajs/react';
import { CircleCheck, FileDiff, FolderGit2, GitBranch, ListChecks, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { cx } from '@/classes';
import BaseButton from '@/components/BaseButton';
import DeleteReviewDialog from '@/components/DeleteReviewDialog';
import EmptyState from '@/components/EmptyState';
import { GroupedList, GroupedListItem, pressable, rowClasses, stretchedLink } from '@/components/GroupedList';
import IconTile from '@/components/IconTile';
import BaseButtonGroup, { BaseButtonGroupItem } from '@/components/BaseButtonGroup';
import PageHeader from '@/components/PageHeader';
import ProgressBar from '@/components/ProgressBar';
import Spinner from '@/components/Spinner';
import { formatDateTime } from '@/format';
import { useReviewDialog } from '@/hooks/useReviewDialog';
import { useShortcuts } from '@/hooks/useShortcuts';
import { isPatchOnly, reviewTitle } from '@/reviews';
import type { Repository, Review, ReviewProgress, ReviewStatus } from '@/types/models';

interface Props {
    reviews: Review[];
    /** By the review's id. */
    progress: Record<number, ReviewProgress>;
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

/** Where the latest round is: its share of decided steps, or why it has none to decide yet. */
function RoundProgress({ progress }: { progress?: ReviewProgress }) {
    if (progress?.status === 'analyzing') {
        return (
            <span className="flex items-center gap-2 text-fg-muted">
                <Spinner className="text-accent" />
                <span className="shimmer">Analisando…</span>
            </span>
        );
    }

    if (progress?.status === 'failed') {
        return <span className="text-danger">A análise falhou</span>;
    }

    if (progress?.status === 'batch_sent') {
        return <span className="text-accent">Lote enviado</span>;
    }

    if (progress?.status === 'closed') {
        return <span className="text-fg-muted">Rodada fechada</span>;
    }

    if (!progress?.steps) {
        return null;
    }

    return (
        <>
            <ProgressBar
                label="Progresso da rodada"
                value={progress.decided}
                total={progress.steps}
                className="min-w-0 flex-1"
            />
            <span className="min-w-20 shrink-0 text-right text-fg-muted tabular-nums" title="Passos decididos">
                {progress.decided} de {progress.steps}
            </span>
        </>
    );
}

export default function Index({ reviews, progress, filter, open, completed }: Props) {
    const tabs = [
        { status: 'open' as const, label: 'Abertas', count: open, href: '/reviews' },
        { status: 'completed' as const, label: 'Concluídas', count: completed, href: '/reviews?status=completed' },
    ];
    const groups = groupByRepository(reviews);

    const openReviewDialog = useReviewDialog();
    const [deleting, setDeleting] = useState<Review | null>(null);
    const [isDeleteOpen, setDeleteOpen] = useState(false);

    function confirmDeletion(review: Review): void {
        setDeleting(review);
        setDeleteOpen(true);
    }

    useShortcuts([{ key: 'n', description: 'Nova revisão', handler: () => openReviewDialog() }]);

    const createButton = (
        <BaseButton variant="primary" icon={<Plus />} onClick={() => openReviewDialog()}>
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
                <BaseButtonGroup className="w-fit" aria-label="Situação das revisões">
                    {tabs.map((tab) => {
                        const isPicked = tab.status === filter;

                        return (
                            <BaseButtonGroupItem
                                key={tab.status}
                                aria-pressed={isPicked}
                                className={cx(isPicked ? 'bg-fill-strong' : 'text-fg-muted')}
                                onClick={() => !isPicked && router.visit(tab.href)}
                            >
                                {tab.label}
                                <span className="rounded-full bg-fill-strong px-1.5 text-xs text-fg-muted tabular-nums">
                                    {tab.count}
                                </span>
                            </BaseButtonGroupItem>
                        );
                    })}
                </BaseButtonGroup>

                {groups.length === 0 &&
                    (filter === 'open' ? (
                        <EmptyState
                            icon={ListChecks}
                            title="Nenhuma revisão aberta"
                            description="Abra uma revisão para percorrer, passo a passo, o que uma branch ou um patch muda."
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
                            className="flex min-w-0 items-center gap-2 px-[22px]"
                            title={group.repository.path}
                        >
                            <FolderGit2 className="shrink-0 text-fg-subtle" aria-hidden="true" />
                            <Link
                                href={`/repositories/${group.repository.id}`}
                                className="truncate rounded-sm font-medium text-fg hover:underline"
                                title={`Histórico de ${group.repository.name}`}
                            >
                                {group.repository.name}
                            </Link>
                        </h2>

                        <GroupedList>
                            {group.reviews.map((review) => (
                                <GroupedListItem key={review.id} inset="icon">
                                    <div className={cx(rowClasses, pressable, 'relative')}>
                                        <IconTile icon={isPatchOnly(review) ? FileDiff : GitBranch} />
                                        <Link
                                            href={`/reviews/${review.id}`}
                                            className={cx(
                                                'flex min-w-0 flex-1 items-center gap-2 text-fg',
                                                !isPatchOnly(review) && 'font-mono text-code',
                                                stretchedLink,
                                            )}
                                        >
                                            {'name' in review.source ? (
                                                <>
                                                    <span className="truncate" title={review.source.name}>
                                                        {review.source.name}
                                                    </span>
                                                    <span className="sr-only">, modo só patch</span>
                                                </>
                                            ) : (
                                                <>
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
                                                </>
                                            )}
                                        </Link>
                                        <span className="flex w-36 shrink-0 items-center justify-end gap-3 sm:w-52">
                                            <RoundProgress progress={progress[review.id]} />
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
                                        <BaseButton
                                            variant="ghost"
                                            size="sm"
                                            icon={<Trash2 />}
                                            className="relative z-10"
                                            aria-label={`Excluir a revisão ${reviewTitle(review)}`}
                                            title="Excluir"
                                            onClick={() => confirmDeletion(review)}
                                        />
                                    </div>
                                </GroupedListItem>
                            ))}
                        </GroupedList>
                    </section>
                ))}

                <DeleteReviewDialog open={isDeleteOpen} onOpenChange={setDeleteOpen} review={deleting} />
            </div>
        </>
    );
}
