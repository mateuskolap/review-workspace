import { Head, Link, router } from '@inertiajs/react';
import {
    BookOpen,
    CalendarClock,
    ChevronRight,
    FileDiff,
    FolderGit2,
    GitCommitHorizontal,
    Trash2,
    TriangleAlert,
} from 'lucide-react';
import { useState } from 'react';

import BaseButton from '@/components/BaseButton';
import ConventionsDialog from '@/components/ConventionsDialog';
import DeleteReviewDialog from '@/components/DeleteReviewDialog';
import FileDisclosure from '@/components/FileDisclosure';
import FilePath from '@/components/FilePath';
import { GroupedList, GroupedListItem, rowClasses } from '@/components/GroupedList';
import Pill, { type PillTone } from '@/components/Pill';
import NextPatchDialog from '@/components/NextPatchDialog';
import PageHeader from '@/components/PageHeader';
import PatchOnlyPill from '@/components/PatchOnlyPill';
import ReviewRequests from '@/components/ReviewRequests';
import ReviewIntent from '@/components/ReviewIntent';
import ReviewScript from '@/components/ReviewScript';
import ReviewSplit from '@/components/ReviewSplit';
import RoundMenu from '@/components/RoundMenu';
import { toast } from '@/components/liquid-glass/glass-toast';
import { formatDateTime, formatMinutes } from '@/format';
import { useReviewEvents } from '@/hooks/useReviewEvents';
import { minutesOf } from '@/parts';
import { isPatchOnly, reviewTitle } from '@/reviews';
import { plural } from '@/steps';
import type {
    Adherence,
    AgentModel,
    AskedRequest,
    Dependencies,
    FileChange,
    Intent,
    Review,
    ReviewRound,
    RoundPart,
    RoundSummary,
    Step,
} from '@/types/models';

interface Props {
    review: Review;
    round: ReviewRound;
    /** All of the review's, the first one first. */
    rounds: RoundSummary[];
    /** The earlier requests this round answers for. */
    requests: AskedRequest[];
    files: FileChange[];
    steps: Step[];
    dependencies: Dependencies;
    /** The parts the panel offers to divide the round into, as the ids of their steps; null when it doesn't. */
    proposal: number[][] | null;
    /** Empty when the round is a single script. */
    parts: RoundPart[];
    /** None when the review goes without the agent's session. */
    intent: Intent | null;
    adherence: Adherence | null;
    models: AgentModel[];
    /** Whether the branch got commits since this round, the latest, for another one to show. */
    has_news: boolean;
}

const statuses: Record<FileChange['status'], { label: string; tone: PillTone }> = {
    added: { label: 'Novo', tone: 'success' },
    modified: { label: 'Alterado', tone: 'neutral' },
    deleted: { label: 'Removido', tone: 'danger' },
    renamed: { label: 'Renomeado', tone: 'accent' },
};

function short(sha: string | null): string {
    return sha?.slice(0, 7) ?? '—';
}

export default function Show({
    review,
    round,
    rounds,
    requests,
    files,
    steps,
    dependencies,
    proposal,
    parts,
    intent,
    adherence,
    models,
    has_news,
}: Props) {
    const [isOpening, setOpening] = useState(false);
    const [isNextPatchOpen, setNextPatchOpen] = useState(false);
    const [isDeleteOpen, setDeleteOpen] = useState(false);
    const [areConventionsOpen, setConventionsOpen] = useState(false);

    // The analysis runs in the background; the server says when the round's status changes, and the page then reads
    // everything, as it may be another round. A connection that opens while the round is analyzing reads it too, as the
    // analysis may have just ended...
    useReviewEvents(review.id, (event) => {
        if (event.type === 'round' || (event.type === 'resync' && round.status === 'analyzing')) {
            router.reload();
        } else if (event.type === 'adherence' || (event.type === 'resync' && round.adherence_status === 'generating')) {
            router.reload({ only: ['round', 'adherence'] });
        } else if (
            event.type === 'evaluation' ||
            (event.type === 'resync' && round.evaluation_status === 'generating')
        ) {
            router.reload({ only: ['round', 'requests'] });
        } else if (event.type === 'titles' || (event.type === 'resync' && round.titles_status === 'generating')) {
            router.reload({ only: ['round', 'parts'] });
        }
    });

    function openNextRound(): void {
        router.post(
            `/reviews/${review.id}/rounds`,
            {},
            {
                onStart: () => setOpening(true),
                onError: (errors) => toast.error(errors.round ?? 'Não foi possível abrir a rodada.'),
                onFinish: () => setOpening(false),
            },
        );
    }

    const batchUrl = `/reviews/${review.id}/batch?round=${round.number}`;

    // Where the review goes on: the step the reviewer last opened, or the first one still waiting for a decision. With
    // nothing left to decide, the script is read again from its start...
    const pending = steps.find((step) => step.decision === 'pending');
    const last = steps.find((step) => step.id === round.last_step_id);
    const started = last !== undefined || steps.some((step) => step.decision !== 'pending');
    const resume = {
        step: (pending && last) ?? pending ?? steps[0],
        label: started ? (pending ? 'Continuar a revisão' : 'Rever o roteiro') : 'Começar a revisão',
    };

    const minutesLeft = minutesOf(steps.filter((step) => step.decision === 'pending'));

    const title = reviewTitle(review);
    const isPatch = isPatchOnly(review);
    // Nobody knows when a patch has a new version, so its next round waits for the reviewer to bring it...
    const awaitsPatch =
        isPatch && rounds.at(-1)?.id === round.id && (round.status === 'batch_sent' || round.status === 'closed');
    const additions = files.reduce((sum, file) => sum + file.additions, 0);
    const deletions = files.reduce((sum, file) => sum + file.deletions, 0);

    const uncommitted = round.uncommitted_files.length;
    const uncommittedWarning =
        uncommitted === 1
            ? '1 arquivo com alterações não commitadas não faz parte desta revisão.'
            : `${uncommitted} arquivos com alterações não commitadas não fazem parte desta revisão.`;

    const commitsHint =
        'head' in review.source
            ? round.number === 1
                ? `De ${round.base_ref}, onde ${review.source.head} saiu de ${review.source.base},\naté ${round.head_ref}, a ponta de ${review.source.head} ao abrir a revisão.`
                : `De ${round.base_ref}, o último commit da rodada anterior,\naté ${round.head_ref}, a ponta de ${review.source.head} ao abrir esta rodada.`
            : undefined;

    return (
        <>
            <Head title={title} />

            <PageHeader
                wide
                title={title}
                meta={
                    <ul className="mt-1.5 flex flex-wrap items-center gap-x-6 gap-y-2 text-fg-muted">
                        <li>
                            <Link
                                href={`/repositories/${review.repository_id}`}
                                className="flex items-center gap-2 rounded-md hover:text-fg"
                                title="Ver as revisões do repositório"
                            >
                                <FolderGit2 className="text-fg-subtle" aria-hidden="true" />
                                <span className="sr-only">Repositório:</span>
                                {review.repository?.name}
                            </Link>
                        </li>
                        <li className="flex items-center gap-2">
                            <RoundMenu reviewId={review.id} round={round} rounds={rounds} />
                        </li>
                        {isPatch ? (
                            <li className="flex items-center">
                                <PatchOnlyPill />
                            </li>
                        ) : (
                            <li className="flex items-center gap-2" title={commitsHint}>
                                <GitCommitHorizontal className="text-fg-subtle" aria-hidden="true" />
                                <span>
                                    Commits <span className="font-mono text-code text-fg">{short(round.base_ref)}</span>
                                    <span aria-hidden="true"> → </span>
                                    <span className="sr-only">até</span>
                                    <span className="font-mono text-code text-fg">{short(round.head_ref)}</span>
                                </span>
                            </li>
                        )}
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
                        <BaseButton
                            variant="ghost"
                            icon={<BookOpen />}
                            title="Ler as skills e as instruções do repositório revisado"
                            onClick={() => setConventionsOpen(true)}
                        >
                            Skills
                        </BaseButton>
                        <BaseButton
                            variant="ghost"
                            icon={<Trash2 />}
                            aria-label="Excluir a revisão"
                            title="Excluir"
                            onClick={() => setDeleteOpen(true)}
                        />
                        {round.status === 'in_review' && resume.step && (
                            <BaseButton
                                variant={pending ? 'primary' : 'secondary'}
                                href={`/reviews/${review.id}/steps/${resume.step.id}`}
                            >
                                {resume.label}
                            </BaseButton>
                        )}
                        {round.status === 'in_review' && !pending && (
                            <BaseButton variant="primary" href={batchUrl}>
                                Fechar a rodada
                            </BaseButton>
                        )}
                        {(round.status === 'batch_sent' || round.status === 'closed') && (
                            <BaseButton variant={has_news || awaitsPatch ? 'secondary' : 'primary'} href={batchUrl}>
                                {round.status === 'batch_sent' ? 'Ver o lote' : 'Ver o fechamento'}
                            </BaseButton>
                        )}
                        {has_news && (
                            <BaseButton
                                variant="primary"
                                loading={isOpening}
                                title="Revisar os commits que a branch ganhou depois desta rodada"
                                onClick={openNextRound}
                            >
                                Abrir a rodada {round.number + 1}
                            </BaseButton>
                        )}
                        {awaitsPatch && (
                            <BaseButton
                                variant="primary"
                                title="Trazer o patch corrigido e revisar só o que mudou"
                                onClick={() => setNextPatchOpen(true)}
                            >
                                Abrir a rodada {round.number + 1}
                            </BaseButton>
                        )}
                        <Pill tone={review.status === 'open' ? 'accent' : 'neutral'} className="px-3 py-1 text-base">
                            {review.status === 'open' ? 'Aberta' : 'Concluída'}
                        </Pill>
                    </>
                }
            />

            <ConventionsDialog
                reviewId={review.id}
                open={areConventionsOpen}
                onOpenChange={setConventionsOpen}
                branch={isPatch ? review.repository?.default_branch : null}
            />
            <NextPatchDialog
                reviewId={review.id}
                number={round.number + 1}
                open={isNextPatchOpen}
                onOpenChange={setNextPatchOpen}
            />
            <DeleteReviewDialog open={isDeleteOpen} onOpenChange={setDeleteOpen} review={review} />

            <div className="@container mx-auto w-full max-w-[100rem] px-8 py-8">
                {/* The change on the left, what is known about it on the right. Without room for both, what is known comes
                    first, as a long script would push it out of sight. Each column keeps its own height, which the
                    script follows to know where it is... */}
                <div className="grid items-start gap-x-8 gap-y-10 @4xl:grid-cols-[minmax(0,1fr)_20rem] @6xl:grid-cols-[minmax(0,1fr)_24rem] @6xl:gap-x-10">
                    <div className="flex min-w-0 flex-col gap-10">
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
                                <GroupedList className="mt-4">
                                    {files.map((file) => (
                                        <GroupedListItem key={file.path} className={rowClasses}>
                                            <Pill tone={statuses[file.status].tone} className="w-24 justify-center">
                                                {statuses[file.status].label}
                                            </Pill>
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
                                                <FilePath path={file.path} />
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
                                                    {!!file.deletions && (
                                                        <span className="text-danger">−{file.deletions}</span>
                                                    )}
                                                    <span className="sr-only">
                                                        {plural(
                                                            file.additions,
                                                            'linha adicionada',
                                                            'linhas adicionadas',
                                                        )}
                                                        , {plural(file.deletions, 'linha removida', 'linhas removidas')}
                                                    </span>
                                                </span>
                                            )}
                                        </GroupedListItem>
                                    ))}
                                </GroupedList>
                            </details>
                        </section>

                        <section className="flex flex-col gap-4" aria-labelledby="review-script">
                            <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-1">
                                <h2 id="review-script" className="text-lg font-semibold text-fg">
                                    Roteiro de revisão
                                </h2>
                                {round.status === 'in_review' && steps.length > 0 && (
                                    <p className="text-fg-muted tabular-nums">
                                        {plural(steps.length, 'passo', 'passos')}
                                        {round.estimated_minutes !== null && (
                                            <span title="Pelo tempo que você costuma levar em passos parecidos">
                                                {' · '}cerca de {formatMinutes(round.estimated_minutes)}
                                                {started && minutesLeft !== null && (
                                                    <>, faltam {formatMinutes(minutesLeft)}</>
                                                )}
                                            </span>
                                        )}
                                    </p>
                                )}
                            </div>

                            <ReviewSplit review={review} round={round} steps={steps} proposal={proposal} />

                            <ReviewScript
                                reviewId={review.id}
                                status={round.status}
                                steps={steps}
                                parts={parts}
                                isNaming={round.titles_status === 'generating'}
                                dependencies={dependencies}
                                isPatch={isPatch}
                            />
                        </section>
                    </div>

                    <aside
                        aria-label="Sobre a mudança"
                        className="order-first flex min-w-0 flex-col gap-8 @4xl:order-none"
                    >
                        {isPatch && (
                            <div role="note" className="flex gap-3 rounded-card bg-fill px-5 py-4">
                                <FileDiff className="mt-0.5 shrink-0 text-fg-subtle" aria-hidden="true" />
                                <div className="flex min-w-0 flex-1 flex-col gap-1">
                                    <p className="font-medium text-fg">Esta revisão só conhece o patch.</p>
                                    <p className="text-fg-muted">
                                        O roteiro e a IA usam só as linhas que ele mostra. Ficam de fora o arquivo
                                        inteiro, quem usa os símbolos em outros lugares do projeto e as referências que
                                        sobraram a um símbolo removido.
                                    </p>
                                </div>
                            </div>
                        )}

                        {uncommitted > 0 && (
                            <div role="note" className="flex gap-3 rounded-card bg-warning-soft px-5 py-4">
                                <TriangleAlert className="mt-0.5 shrink-0 text-warning" aria-hidden="true" />
                                <div className="flex min-w-0 flex-1 flex-col gap-1">
                                    <p className="font-medium text-fg">{uncommittedWarning}</p>
                                    <p className="text-fg-muted">
                                        Faça o commit delas na branch, e elas entram na próxima rodada.
                                    </p>
                                    <FileDisclosure files={round.uncommitted_files} />
                                </div>
                            </div>
                        )}

                        {requests.length > 0 && (
                            <ReviewRequests
                                reviewId={review.id}
                                round={round}
                                requests={requests}
                                steps={steps}
                                models={models}
                                isCurrent={rounds.at(-1)?.id === round.id && review.status === 'open'}
                            />
                        )}

                        <ReviewIntent
                            review={review}
                            round={round}
                            steps={steps}
                            intent={intent}
                            adherence={adherence}
                            models={models}
                        />
                    </aside>
                </div>
            </div>
        </>
    );
}
