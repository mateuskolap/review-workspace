import { Head, usePoll } from '@inertiajs/react';
import { CalendarClock, ChevronRight, FolderGit2, GitCommitHorizontal, Layers, TriangleAlert } from 'lucide-react';
import { useEffect } from 'react';

import { cx } from '@/classes';
import BaseButton from '@/components/BaseButton';
import PageHeader from '@/components/PageHeader';
import ReviewScript from '@/components/ReviewScript';
import { formatDateTime } from '@/format';
import { plural } from '@/steps';
import type { FileChange, Review, ReviewRound, Step } from '@/types/models';

interface Props {
    review: Review;
    round: ReviewRound;
    files: FileChange[];
    steps: Step[];
}

const statuses: Record<FileChange['status'], { label: string; className: string }> = {
    added: { label: 'Novo', className: 'border-success/40 text-success' },
    modified: { label: 'Alterado', className: 'border-border-strong text-fg-muted' },
    deleted: { label: 'Removido', className: 'border-danger/40 text-danger' },
    renamed: { label: 'Renomeado', className: 'border-accent/40 text-accent' },
};

function short(sha: string | null): string {
    return sha?.slice(0, 7) ?? '—';
}

/** A path with its folder shown quieter than the file name the eye looks for. */
function Path({ path }: { path: string }) {
    const slash = path.lastIndexOf('/');

    return (
        <>
            <span className="text-fg-muted">{path.slice(0, slash + 1)}</span>
            <span className="text-fg">{path.slice(slash + 1)}</span>
        </>
    );
}

export default function Show({ review, round, files, steps }: Props) {
    // The analysis runs in the background; the page asks for the round until its script is ready...
    const { start, stop } = usePoll(1500, { only: ['round', 'steps'] }, { autoStart: false });

    useEffect(
        () => (round.status === 'analyzing' ? start() : stop()),
        // The poll's controls are new functions on each render; only the status decides.
        // oxlint-disable-next-line react-hooks/exhaustive-deps
        [round.status],
    );

    // Where the review goes on: the first step still waiting for a decision, or the start of the script...
    const pending = steps.find((step) => step.decision === 'pending');
    const started = steps.some((step) => step.decision !== 'pending');
    const resume = {
        step: pending ?? steps[0],
        label: started ? (pending ? 'Continuar a revisão' : 'Rever o roteiro') : 'Começar a revisão',
    };

    const title = `${review.source.head} → ${review.source.base}`;
    const additions = files.reduce((sum, file) => sum + file.additions, 0);
    const deletions = files.reduce((sum, file) => sum + file.deletions, 0);

    const uncommitted = round.uncommitted_files.length;
    const uncommittedWarning =
        uncommitted === 1
            ? '1 arquivo com alterações não commitadas não faz parte desta revisão.'
            : `${uncommitted} arquivos com alterações não commitadas não fazem parte desta revisão.`;

    const commitsHint = `De ${round.base_ref}, onde ${review.source.head} saiu de ${review.source.base},\naté ${round.head_ref}, a ponta de ${review.source.head} ao abrir a revisão.`;

    return (
        <>
            <Head title={title} />

            <PageHeader
                title={title}
                meta={
                    <ul className="mt-1.5 flex flex-wrap items-center gap-x-6 gap-y-2 text-fg-muted">
                        <li className="flex items-center gap-2" title={review.repository?.path}>
                            <FolderGit2 className="text-fg-subtle" aria-hidden="true" />
                            <span className="sr-only">Repositório:</span>
                            {review.repository?.name}
                        </li>
                        <li className="flex items-center gap-2">
                            <Layers className="text-fg-subtle" aria-hidden="true" />
                            Rodada {round.number}
                        </li>
                        <li className="flex items-center gap-2" title={commitsHint}>
                            <GitCommitHorizontal className="text-fg-subtle" aria-hidden="true" />
                            <span>
                                Commits <span className="font-mono text-code text-fg">{short(round.base_ref)}</span>
                                <span aria-hidden="true"> → </span>
                                <span className="sr-only">até</span>
                                <span className="font-mono text-code text-fg">{short(round.head_ref)}</span>
                            </span>
                        </li>
                        <li className="flex items-center gap-2">
                            <CalendarClock className="text-fg-subtle" aria-hidden="true" />
                            <span>
                                Criada em <time dateTime={review.created_at}>{formatDateTime(review.created_at)}</time>
                            </span>
                        </li>
                    </ul>
                }
                actions={
                    <>
                        {round.status === 'in_review' && resume.step && (
                            <BaseButton variant="primary" href={`/reviews/${review.id}/steps/${resume.step.id}`}>
                                {resume.label}
                            </BaseButton>
                        )}
                        <span
                            className={cx(
                                'rounded-full border px-3 py-1 font-medium',
                                review.status === 'open'
                                    ? 'border-accent/40 text-accent'
                                    : 'border-border text-fg-muted',
                            )}
                        >
                            {review.status === 'open' ? 'Aberta' : 'Concluída'}
                        </span>
                    </>
                }
            />

            <div className="mx-auto flex w-full max-w-5xl flex-col gap-10 px-8 py-8">
                {uncommitted > 0 && (
                    <div
                        role="note"
                        className="flex gap-3 rounded-2xl border border-warning/40 bg-warning-soft px-5 py-4"
                    >
                        <TriangleAlert className="mt-0.5 shrink-0 text-warning" aria-hidden="true" />
                        <div className="flex min-w-0 flex-1 flex-col gap-1">
                            <p className="font-medium text-fg">{uncommittedWarning}</p>
                            <p className="text-fg-muted">
                                Para incluí-las, faça o commit na branch e abra uma nova revisão.
                            </p>
                            <details className="group mt-2">
                                <summary className="flex w-fit cursor-pointer list-none items-center gap-1 rounded-sm text-fg-muted hover:text-fg [&::-webkit-details-marker]:hidden">
                                    <ChevronRight
                                        className="transition-transform group-open:rotate-90"
                                        aria-hidden="true"
                                    />
                                    <span className="group-open:hidden">Ver os arquivos</span>
                                    <span className="hidden group-open:inline">Ocultar os arquivos</span>
                                </summary>
                                <ul className="mt-2 flex flex-col gap-1 pl-5">
                                    {round.uncommitted_files.map((path) => (
                                        <li key={path} className="font-mono text-code break-all">
                                            <Path path={path} />
                                        </li>
                                    ))}
                                </ul>
                            </details>
                        </div>
                    </div>
                )}

                <section aria-labelledby="changed-files">
                    <details className="group">
                        <summary className="flex cursor-pointer list-none items-baseline gap-2 rounded-sm [&::-webkit-details-marker]:hidden">
                            <ChevronRight
                                className="shrink-0 translate-y-1 text-fg-muted transition-transform group-open:rotate-90"
                                aria-hidden="true"
                            />
                            <div className="flex flex-1 flex-wrap items-baseline justify-between gap-x-6 gap-y-1">
                                <h2 id="changed-files" className="text-lg font-semibold text-fg">
                                    Arquivos alterados
                                </h2>
                                <p className="flex items-baseline gap-4 text-fg-muted tabular-nums">
                                    <span>{plural(files.length, 'arquivo', 'arquivos')}</span>
                                    <span className="font-mono text-code">
                                        <span className="text-success">+{additions}</span>
                                        <span className="ml-2 text-danger">−{deletions}</span>
                                    </span>
                                    <span className="sr-only">
                                        {plural(additions, 'linha adicionada', 'linhas adicionadas')},{' '}
                                        {plural(deletions, 'linha removida', 'linhas removidas')}
                                    </span>
                                </p>
                            </div>
                        </summary>
                        <ul className="mt-4 divide-y divide-border overflow-hidden rounded-2xl border border-border bg-raised">
                            {files.map((file) => (
                                <li key={file.path} className="flex items-center gap-4 px-5 py-3.5">
                                    <span
                                        className={cx(
                                            'w-24 shrink-0 rounded-md border px-2 py-0.5 text-center text-sm font-medium',
                                            statuses[file.status].className,
                                        )}
                                    >
                                        {statuses[file.status].label}
                                    </span>
                                    <span className="min-w-0 flex-1 font-mono text-code break-all">
                                        {file.old_path && file.old_path !== file.path && (
                                            <>
                                                <span className="text-fg-muted">{file.old_path}</span>
                                                <span className="text-fg-subtle" aria-hidden="true">
                                                    {' → '}
                                                </span>
                                                <span className="sr-only">para</span>
                                            </>
                                        )}
                                        <Path path={file.path} />
                                    </span>
                                    {file.binary ? (
                                        <span className="shrink-0 text-fg-muted">binário</span>
                                    ) : file.additions + file.deletions === 0 ? (
                                        <span className="shrink-0 text-fg-muted">sem alterações</span>
                                    ) : (
                                        <span className="flex shrink-0 gap-2 font-mono text-code tabular-nums">
                                            {!!file.additions && (
                                                <span className="text-success">+{file.additions}</span>
                                            )}
                                            {!!file.deletions && <span className="text-danger">−{file.deletions}</span>}
                                            <span className="sr-only">
                                                {plural(file.additions, 'linha adicionada', 'linhas adicionadas')},{' '}
                                                {plural(file.deletions, 'linha removida', 'linhas removidas')}
                                            </span>
                                        </span>
                                    )}
                                </li>
                            ))}
                        </ul>
                    </details>
                </section>

                <section className="flex flex-col gap-4" aria-labelledby="review-script">
                    <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-1">
                        <h2 id="review-script" className="text-lg font-semibold text-fg">
                            Roteiro de revisão
                        </h2>
                        {round.status === 'in_review' && steps.length > 0 && (
                            <p className="text-fg-muted tabular-nums">{plural(steps.length, 'passo', 'passos')}</p>
                        )}
                    </div>

                    <ReviewScript reviewId={review.id} status={round.status} steps={steps} />
                </section>
            </div>
        </>
    );
}
