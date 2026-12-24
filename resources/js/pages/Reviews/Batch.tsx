import { Head, Link, router } from '@inertiajs/react';
import {
    ArrowLeft,
    Bot,
    ChevronRight,
    CircleAlert,
    CircleCheck,
    Copy,
    FolderGit2,
    GitCommitHorizontal,
    Layers,
    RotateCw,
    Scaling,
    Send,
    TriangleAlert,
} from 'lucide-react';
import { type ReactNode, useState } from 'react';

import AgentAnswer from '@/components/AgentAnswer';
import BaseButton from '@/components/BaseButton';
import BaseField from '@/components/BaseField';
import BaseSelect from '@/components/BaseSelect';
import BaseTextarea from '@/components/BaseTextarea';
import EmptyState from '@/components/EmptyState';
import FileDisclosure from '@/components/FileDisclosure';
import { GroupedList, GroupedListItem, pressable, rowClasses, stretchedLink } from '@/components/GroupedList';
import { toast } from '@/components/liquid-glass/glass-toast';
import NextPatchDialog from '@/components/NextPatchDialog';
import PageHeader from '@/components/PageHeader';
import PatchOnlyPill from '@/components/PatchOnlyPill';
import Prose from '@/components/Prose';
import ReviewRequests from '@/components/ReviewRequests';
import RoundMenu from '@/components/RoundMenu';
import { cx } from '@/classes';
import { decisions } from '@/decisions';
import { formatDateTime, formatMinutes } from '@/format';
import { useBatchModel } from '@/hooks/useAiModel';
import { useReviewEvents } from '@/hooks/useReviewEvents';
import { isPatchOnly, reviewTitle } from '@/reviews';
import { isCollapsed, plural } from '@/steps';
import type {
    AgentModel,
    AskedRequest,
    Delivery,
    Destination,
    MessageStatus,
    RepositorySettings,
    Review,
    ReviewRound,
    RoundSummary,
    Step,
} from '@/types/models';

interface Props {
    review: Review;
    round: ReviewRound;
    /** All of the review's, the first one first. */
    rounds: RoundSummary[];
    steps: Step[];
    /** Whether the round is over the limits of its repository. */
    is_large: boolean;
    /** The requests that go in the batch: the round's own, and the earlier ones that were not met. */
    requests: AskedRequest[];
    /** The round's own requests and the earlier ones it answers for, whatever became of them. */
    asked: AskedRequest[];
    /** Null in a review of a patch: nobody knows which branch it goes in, so the reviewer takes the batch to the agent. */
    destination: Destination | null;
    /** The text of the batch: as the panel writes it, or as it was last sent. */
    body: string;
    /** What the round handed to the agent, oldest first. */
    deliveries: Delivery[];
    /** The agent's name. */
    agent: string;
    models: AgentModel[];
    /** Whether the branch got something since the round, for the next one to show. */
    has_news: boolean;
}

const answerStatus: Record<Delivery['status'], MessageStatus> = {
    sending: 'generating',
    done: 'ready',
    failed: 'failed',
    by_hand: 'ready',
};

/** The end of a round: what was decided, the batch of requests for the agent, and its work on them as it happens. */
export default function Batch({
    review,
    round,
    rounds,
    steps,
    is_large,
    requests,
    asked,
    destination,
    body,
    deliveries: loaded,
    agent,
    models,
    has_news,
}: Props) {
    const [pushed, setPushed] = useState<Record<number, Delivery>>({});
    const [isBusy, setBusy] = useState(false);
    const [isNextPatchOpen, setNextPatchOpen] = useState(false);

    // What the agent is doing goes straight to the screen; once it ends, what the page read wins...
    const deliveries = loaded.map((delivery) =>
        delivery.status === 'sending' ? (pushed[delivery.id] ?? delivery) : delivery,
    );
    const isWithAgent = deliveries.some((delivery) => delivery.status === 'sending');
    const lastBatch = deliveries.findLast((delivery) => delivery.kind === 'batch');
    const isOpen = round.status === 'in_review';
    const undecided = steps.filter((step) => step.decision === 'pending' || step.decision === 'doubt');
    const title = reviewTitle(review);
    const isPatch = isPatchOnly(review);
    const uncommitted = destination?.uncommitted_files ?? [];

    // Only the latest round goes on: to another batch, to the next round, or to the end of the review...
    const latest = rounds.at(-1) ?? round;
    const isLatest = latest.id === round.id;
    const isOver = isLatest && !isWithAgent && (round.status === 'batch_sent' || round.status === 'closed');
    const earlier = asked.filter((request) => request.round.id !== round.id);
    const isUnevaluated = isOpen && earlier.some((request) => request.status === 'sent');
    const isOwed = asked.some((request) => request.status !== 'addressed' && request.status !== 'dismissed');
    const hasLeftovers = uncommitted.some((path) => !(deliveries[0]?.uncommitted_before ?? []).includes(path));
    // Without a commit there is no next round, so the batch goes again or the reviewer gives up on it...
    const isStuck = isOver && round.status === 'batch_sent' && !has_news;
    const canResend =
        round.status === 'batch_sent' &&
        isLatest &&
        !isWithAgent &&
        (lastBatch?.status === 'failed' || (isStuck && lastBatch?.status === 'done' && !hasLeftovers && isOwed));

    useReviewEvents(review.id, (event) => {
        if (event.type === 'delivery') {
            setPushed((current) => ({ ...current, [event.delivery.id]: event.delivery }));
        }

        const hasEnded = event.type === 'delivery' && event.delivery.status !== 'sending';
        const mayHaveEnded = event.type === 'resync' && isWithAgent;

        // An open round keeps the text being written...
        if (hasEnded || mayHaveEnded || event.type === 'evaluation' || (event.type === 'round' && !isOpen)) {
            router.reload();
        }
    });

    function post(path: string, data: Record<string, string | boolean>, failure: string): void {
        router.post(`/reviews/${review.id}/${path}`, data, {
            preserveScroll: true,
            preserveState: true,
            onStart: () => setBusy(true),
            onError: (errors) => toast.error(Object.values(errors)[0] ?? failure),
            onFinish: () => setBusy(false),
        });
    }

    function send(text: string, model: string | null, byHand: boolean): void {
        post(
            'batch',
            { body: text, ...(model && { model }), ...(byHand && { by_hand: true }) },
            'Não foi possível enviar o lote.',
        );
    }

    const editor = (
        <Editor
            // Written again when a decision changes, or when the batch goes out and comes back...
            key={body}
            roundId={round.id}
            body={body}
            agent={agent}
            models={models}
            canSend={undecided.length === 0 && !isUnevaluated}
            isPatch={isPatch}
            canDeliver={!isPatch && review.agent_session_id !== null}
            hasFolder={destination !== null && destination.folder !== null}
            isRetry={!isOpen}
            isBusy={isBusy}
            onSend={send}
        />
    );

    const completeButton = (
        <BaseButton
            variant="primary"
            loading={isBusy}
            onClick={() => post('closure', {}, 'Não foi possível concluir a revisão.')}
        >
            Concluir a revisão
        </BaseButton>
    );

    return (
        <>
            <Head title={`Fechamento da rodada · ${title}`} />

            <PageHeader
                wide
                title="Fechamento da rodada"
                meta={
                    <ul className="mt-1.5 flex flex-wrap items-center gap-x-6 gap-y-2 text-fg-muted">
                        <li>
                            <Link
                                href={`/reviews/${review.id}`}
                                className="flex items-center gap-2 rounded-md hover:text-fg"
                                title="Voltar à visão geral da revisão"
                            >
                                <ArrowLeft className="text-fg-subtle" aria-hidden="true" />
                                {title}
                            </Link>
                        </li>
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
                        {isPatch && (
                            <li className="flex items-center">
                                <PatchOnlyPill />
                            </li>
                        )}
                    </ul>
                }
            />

            <div className="@container mx-auto w-full max-w-[100rem] px-8 py-8">
                <div className="grid items-start gap-x-8 gap-y-10 @4xl:grid-cols-[minmax(0,1fr)_20rem] @6xl:grid-cols-[minmax(0,1fr)_24rem] @6xl:gap-x-10">
                    <div className="flex min-w-0 flex-col gap-8">
                        {(round.status === 'analyzing' || round.status === 'failed') && (
                            <EmptyState
                                icon={Layers}
                                title="Esta rodada ainda não tem o que fechar"
                                description="O roteiro precisa estar pronto e revisado antes."
                            />
                        )}

                        {isOpen && undecided.length > 0 && <Undecided reviewId={review.id} steps={undecided} />}

                        {isOpen && earlier.length > 0 && (
                            <>
                                {isUnevaluated && round.evaluation_status !== 'generating' && (
                                    <Notice title="Há pedidos sem avaliação.">
                                        <p className="text-fg-muted">
                                            Eles impedem o fechamento. Diga se cada um foi atendido, ou dispense-o.
                                        </p>
                                    </Notice>
                                )}
                                <ReviewRequests
                                    reviewId={review.id}
                                    round={round}
                                    requests={earlier}
                                    steps={steps}
                                    models={models}
                                    isCurrent={isLatest}
                                />
                            </>
                        )}

                        {isOpen && requests.length > 0 && editor}

                        {isOpen && requests.length === 0 && undecided.length === 0 && !isUnevaluated && (
                            <EmptyState
                                icon={CircleCheck}
                                title="Nenhum pedido nesta rodada"
                                description="Não há nada para o agente corrigir. Ao concluir a revisão, as decisões não mudam mais."
                            >
                                {completeButton}
                            </EmptyState>
                        )}

                        {round.status === 'closed' && (
                            <EmptyState
                                icon={CircleCheck}
                                title={
                                    isLatest && review.status === 'completed' ? 'Revisão concluída' : 'Rodada fechada'
                                }
                                description="Não ficou nenhum pedido para o agente."
                            >
                                {isLatest && review.status === 'open' && !has_news && completeButton}
                            </EmptyState>
                        )}

                        {deliveries.map((delivery) => (
                            <Handed key={delivery.id} delivery={delivery} agent={agent} models={models} />
                        ))}

                        {isLatest && !isWithAgent && deliveries.length > 0 && uncommitted.length > 0 && (
                            <Leftovers
                                files={uncommitted}
                                before={deliveries[0].uncommitted_before}
                                canAsk={review.agent_session_id !== null && lastBatch?.status !== 'by_hand'}
                                isBusy={isBusy}
                                onAsk={() => post('commit-request', {}, 'Não foi possível pedir o commit.')}
                            />
                        )}

                        {!isLatest && (
                            <NextStep
                                title={`A rodada ${latest.number} já foi aberta`}
                                description="Ela mostra só o que mudou depois desta."
                            >
                                <BaseButton variant="primary" href={`/reviews/${review.id}`}>
                                    Ir para a rodada {latest.number}
                                </BaseButton>
                            </NextStep>
                        )}

                        {isOver && has_news && (
                            <NextStep
                                title="A branch tem commits novos"
                                description={`A rodada ${round.number + 1} mostra só o que mudou depois desta${
                                    review.status === 'completed' ? ', e a revisão volta a ficar aberta' : ''
                                }.`}
                            >
                                <BaseButton
                                    variant="primary"
                                    loading={isBusy}
                                    onClick={() => post('rounds', {}, 'Não foi possível abrir a rodada.')}
                                >
                                    Abrir a rodada {round.number + 1}
                                </BaseButton>
                            </NextStep>
                        )}

                        {isPatch && isOver && (
                            <NextStep
                                title={
                                    review.status === 'completed' ? 'A mudança continuou?' : 'Traga o patch corrigido'
                                }
                                description={`A rodada ${round.number + 1} parte de um novo patch, com a mudança inteira, e mostra só o que mudou em relação ao desta${
                                    review.status === 'completed' ? '. A revisão volta a ficar aberta' : ''
                                }.${isOwed ? ' Para concluir a revisão sem isso, dispense os pedidos.' : ''}`}
                            >
                                <BaseButton
                                    variant={review.status === 'completed' || !isOwed ? 'secondary' : 'primary'}
                                    onClick={() => setNextPatchOpen(true)}
                                >
                                    Abrir a rodada {round.number + 1}
                                </BaseButton>
                                {isStuck && !isOwed && review.status === 'open' && completeButton}
                            </NextStep>
                        )}

                        {isStuck && !isPatch && review.status === 'completed' && (
                            <NextStep
                                title="Revisão concluída"
                                description="Se a branch ganhar commits novos, dá para abrir outra rodada."
                            />
                        )}

                        {isStuck && destination && review.status === 'open' && (
                            <NextStep
                                title={
                                    lastBatch?.status === 'by_hand'
                                        ? 'Esperando os commits do agente'
                                        : 'Ainda não há commits novos na branch'
                                }
                                description={
                                    isOwed
                                        ? `A próxima rodada se abre com o que for commitado em ${destination.branch}. Para concluir a revisão sem isso, dispense os pedidos.`
                                        : 'Nenhum pedido ficou por atender.'
                                }
                            >
                                <BaseButton
                                    icon={<RotateCw />}
                                    variant={isOwed ? 'secondary' : 'ghost'}
                                    onClick={() => router.reload()}
                                >
                                    Conferir de novo
                                </BaseButton>
                                {!isOwed && completeButton}
                            </NextStep>
                        )}

                        {isStuck && review.status === 'open' && (
                            <ReviewRequests
                                reviewId={review.id}
                                round={round}
                                requests={asked.filter((request) => request.status !== 'addressed')}
                                steps={steps}
                                models={models}
                                isCurrent
                            />
                        )}

                        {canResend && editor}
                    </div>

                    <aside
                        aria-label="Sobre a rodada"
                        className="order-first flex min-w-0 flex-col gap-8 @4xl:order-none"
                    >
                        <Summary steps={steps} />
                        {is_large && review.repository && (
                            <TooLarge round={round} steps={steps} limits={review.repository.settings} />
                        )}
                        {(requests.length > 0 || deliveries.length > 0) && (
                            <Workplace review={review} agent={agent} destination={destination} isOpen={isOpen} />
                        )}
                    </aside>
                </div>
            </div>

            <NextPatchDialog
                reviewId={review.id}
                number={round.number + 1}
                open={isNextPatchOpen}
                onOpenChange={setNextPatchOpen}
            />
        </>
    );
}

function Notice({ title, children }: { title: string; children: ReactNode }) {
    return (
        <div role="note" className="flex gap-3 rounded-card bg-warning-soft px-5 py-4">
            <TriangleAlert className="mt-0.5 shrink-0 text-warning" aria-hidden="true" />
            <div className="flex min-w-0 flex-1 flex-col gap-1">
                <p className="font-medium text-fg">{title}</p>
                {children}
            </div>
        </div>
    );
}

/** Where the review goes from a round that is over. */
function NextStep({ title, description, children }: { title: string; description: string; children?: ReactNode }) {
    return (
        <section
            aria-label="Próxima rodada"
            className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3 rounded-card bg-fill px-5 py-4"
        >
            <div className="flex min-w-0 flex-1 basis-72 flex-col gap-0.5">
                <h2 className="font-medium text-fg">{title}</h2>
                <p className="text-fg-muted">{description}</p>
            </div>
            {children && <div className="flex flex-wrap items-center gap-3">{children}</div>}
        </section>
    );
}

/** The steps that keep the round open, each a click away. */
function Undecided({ reviewId, steps }: { reviewId: number; steps: Step[] }) {
    return (
        <section aria-labelledby="undecided" className="flex flex-col gap-4">
            <Notice
                title={
                    steps.length === 1
                        ? '1 passo ainda precisa de uma decisão.'
                        : `${steps.length} passos ainda precisam de uma decisão.`
                }
            >
                <p className="text-fg-muted">
                    Passos pendentes ou com dúvida impedem o fechamento. Aprove, peça alteração ou peça reversão.
                </p>
            </Notice>
            <h2 id="undecided" className="sr-only">
                Passos sem decisão
            </h2>
            <GroupedList className="max-h-80 overflow-y-auto">
                {steps.map((step) => {
                    const decision = decisions[step.decision];

                    return (
                        <GroupedListItem key={step.id}>
                            <div className={cx(rowClasses, pressable, 'relative')}>
                                <span className="w-7 shrink-0 text-right font-mono text-code text-fg-muted tabular-nums">
                                    {step.position}
                                </span>
                                <Link
                                    href={`/reviews/${reviewId}/steps/${step.id}`}
                                    className={cx(
                                        'min-w-0 flex-1 font-mono text-code break-all text-fg',
                                        stretchedLink,
                                    )}
                                >
                                    {step.symbol_name ?? step.file_path}
                                </Link>
                                <span className={cx('flex shrink-0 items-center gap-1.5', decision.text)}>
                                    <decision.icon aria-hidden="true" />
                                    {decision.label}
                                </span>
                            </div>
                        </GroupedListItem>
                    );
                })}
            </GroupedList>
        </section>
    );
}

interface EditorProps {
    roundId: number;
    body: string;
    agent: string;
    models: AgentModel[];
    canSend: boolean;
    isPatch: boolean;
    /** Whether the panel can hand it to the agent, instead of the reviewer. */
    canDeliver: boolean;
    hasFolder: boolean;
    isRetry: boolean;
    isBusy: boolean;
    onSend: (text: string, model: string | null, byHand: boolean) => void;
}

/** What the reviewer changed in the text, kept while they go back to a step; gone once the panel writes another one. */
function draftOf(key: string, body: string): string {
    try {
        const draft = JSON.parse(sessionStorage.getItem(key) ?? 'null') as { body: string; text: string } | null;

        return draft?.body === body ? draft.text : body;
    } catch {
        return body;
    }
}

function Editor({
    roundId,
    body,
    agent,
    models,
    canSend,
    isPatch,
    canDeliver,
    hasFolder,
    isRetry,
    isBusy,
    onSend,
}: EditorProps) {
    const draftKey = `batch-draft:${roundId}`;
    const [text, setText] = useState(() => draftOf(draftKey, body));
    const [hasCopied, setCopied] = useState(false);
    const [model, setModel] = useBatchModel(models);

    const agentsChoice = `Padrão do ${agent}`;
    const isEmpty = text.trim() === '';

    function edit(next: string): void {
        setText(next);
        sessionStorage.setItem(draftKey, JSON.stringify({ body, text: next }));
    }

    async function copy(): Promise<void> {
        try {
            await navigator.clipboard.writeText(text);
            setCopied(true);
            toast.success('Lote copiado.');
        } catch {
            toast.error('O navegador não deixou copiar. Selecione o texto e copie à mão.');
        }
    }

    return (
        <section aria-labelledby="batch-title" className="flex flex-col gap-4">
            <div className="flex flex-col gap-1">
                <h2 id="batch-title" className="text-lg font-semibold text-fg">
                    {isRetry ? 'Enviar o lote de novo' : 'Lote para o agente'}
                </h2>
                <p className="text-fg-muted">
                    {canDeliver
                        ? `O ${agent} recebe este texto na sessão que escreveu o código e pode editar os arquivos. Depois do envio, as decisões não mudam mais.`
                        : isPatch
                          ? 'Um patch não diz em que branch o agente deve trabalhar. Copie o lote, leve-o ao agente e marque-o como enviado.'
                          : 'Esta revisão não tem uma sessão do agente. Copie o lote, leve-o ao agente e marque-o como enviado.'}
                </p>
            </div>

            <BaseField
                label="Texto do lote"
                hint={
                    isRetry
                        ? undefined
                        : isPatch
                          ? 'Edite por último: mudar uma decisão monta o texto de novo.'
                          : 'Edite por último: mudar uma decisão, a branch em checkout ou os arquivos sem commit monta o texto de novo.'
                }
            >
                {(control) => (
                    <BaseTextarea
                        {...control}
                        value={text}
                        onChange={edit}
                        rows={22}
                        placeholder="O que o agente deve corrigir"
                        className="font-mono text-code"
                    />
                )}
            </BaseField>

            <div className="flex flex-wrap items-center justify-end gap-3">
                {canDeliver && (
                    <div className="mr-auto w-64">
                        <BaseSelect
                            aria-label="Modelo que aplica o lote"
                            value={models.find((candidate) => candidate.id === model)?.label ?? agentsChoice}
                            onChange={(label) =>
                                setModel(models.find((candidate) => candidate.label === label)?.id ?? null)
                            }
                            options={[agentsChoice, ...models.map((candidate) => candidate.label)]}
                            placeholder="Escolha um modelo"
                            searchable={false}
                        />
                    </div>
                )}
                {(hasCopied || !canDeliver) && (
                    <BaseButton
                        disabled={isBusy || !canSend || isEmpty}
                        title="Fecha a rodada sem enviar pelo painel"
                        onClick={() => onSend(text, null, true)}
                    >
                        Marcar como enviado
                    </BaseButton>
                )}
                <BaseButton
                    variant={canDeliver ? 'secondary' : 'primary'}
                    icon={<Copy />}
                    disabled={isEmpty}
                    onClick={() => void copy()}
                >
                    Copiar
                </BaseButton>
                {canDeliver && (
                    <BaseButton
                        variant="primary"
                        icon={<Send />}
                        loading={isBusy}
                        disabled={!canSend || !hasFolder || isEmpty}
                        onClick={() => onSend(text, model, false)}
                    >
                        Enviar ao agente
                    </BaseButton>
                )}
            </div>
        </section>
    );
}

/** One thing the round handed to the agent, and what the agent did about it. */
function Handed({ delivery, agent, models }: { delivery: Delivery; agent: string; models: AgentModel[] }) {
    const isByHand = delivery.status === 'by_hand';
    const model = models.find((candidate) => candidate.id === delivery.model)?.label ?? delivery.model;
    const Icon = delivery.kind === 'commit' ? GitCommitHorizontal : Send;

    return (
        <section aria-label={delivery.kind === 'batch' ? 'Lote' : 'Pedido de commit'} className="flex flex-col gap-4">
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                <Icon className="shrink-0 text-fg-subtle" aria-hidden="true" />
                <h2 className="text-lg font-semibold text-fg">
                    {delivery.kind === 'commit'
                        ? 'Pedido de commit'
                        : isByHand
                          ? 'Lote levado por você ao agente'
                          : 'Lote enviado'}
                </h2>
                <time dateTime={delivery.created_at} className="text-fg-muted">
                    {formatDateTime(delivery.created_at)}
                </time>
            </div>
            <details className="group rounded-card bg-fill px-5 py-3">
                <summary className="flex cursor-pointer list-none items-center gap-1 rounded-sm text-fg-muted hover:text-fg [&::-webkit-details-marker]:hidden">
                    <ChevronRight className="transition-transform group-open:rotate-90" aria-hidden="true" />
                    Texto {isByHand ? 'do lote' : 'enviado'}
                </summary>
                <p className="mt-3 max-h-96 overflow-y-auto font-mono text-code break-words whitespace-pre-wrap text-fg">
                    {delivery.body}
                </p>
            </details>
            {isByHand ? (
                <p className="text-fg-muted">O painel não acompanha o que o agente faz fora dele.</p>
            ) : (
                <AgentAnswer
                    content={delivery.content}
                    events={delivery.events}
                    status={answerStatus[delivery.status]}
                    error={delivery.error}
                    failure="O agente não terminou"
                    signature={`Feito com ${model ?? `o modelo padrão do ${agent}`}`}
                />
            )}
        </section>
    );
}

interface LeftoversProps {
    files: string[];
    before: string[];
    canAsk: boolean;
    isBusy: boolean;
    onAsk: () => void;
}

/** What is still uncommitted after the agent, which the next round would miss. */
function Leftovers({ files, before, canAsk, isBusy, onAsk }: LeftoversProps) {
    const isAllFromBefore = files.every((path) => before.includes(path));
    const isOffered = canAsk && !isAllFromBefore;
    const count = files.length === 1 ? '1 arquivo' : `${files.length} arquivos`;

    return (
        <Notice
            title={
                isAllFromBefore
                    ? `${count} com alterações sem commit, de antes do lote.`
                    : `${count} com alterações sem commit.`
            }
        >
            <p className="text-fg-muted">Só o que está commitado entra na próxima rodada.</p>
            <FileDisclosure
                files={files}
                noteOf={(path) => (!isAllFromBefore && before.includes(path) ? 'já estava assim antes do lote' : null)}
            />
            <div className="mt-3 flex flex-wrap gap-3">
                {isOffered && (
                    <BaseButton icon={<GitCommitHorizontal />} loading={isBusy} onClick={onAsk}>
                        Pedir ao agente que commite
                    </BaseButton>
                )}
                <BaseButton
                    variant={isOffered ? 'ghost' : 'secondary'}
                    icon={<RotateCw />}
                    onClick={() => router.reload()}
                >
                    Conferir de novo
                </BaseButton>
            </div>
        </Notice>
    );
}

function Summary({ steps }: { steps: Step[] }) {
    const rows = (['approved', 'change_requested', 'revert_requested', 'doubt', 'pending'] as const).map(
        (decision) => ({
            ...decisions[decision],
            decision,
            count: steps.filter((step) => step.decision === decision).length,
        }),
    );

    return (
        <section aria-labelledby="round-summary" className="flex flex-col gap-4">
            <div className="flex items-baseline justify-between gap-3">
                <h2 id="round-summary" className="text-lg font-semibold text-fg">
                    Resumo
                </h2>
                <p className="text-fg-muted tabular-nums">{plural(steps.length, 'passo', 'passos')}</p>
            </div>
            <GroupedList>
                {rows.map((row) => (
                    <GroupedListItem key={row.decision} className={cx(rowClasses, !row.count && 'text-fg-muted')}>
                        <row.icon className={cx('shrink-0', row.text)} aria-hidden="true" />
                        <span className="flex-1">{row.label}</span>
                        <span className="tabular-nums">{row.count}</span>
                    </GroupedListItem>
                ))}
            </GroupedList>
        </section>
    );
}

/** A word for the next time: how far over the limits the round was. */
function TooLarge({ round, steps, limits }: { round: ReviewRound; steps: Step[]; limits: RepositorySettings }) {
    const count = steps.filter((step) => !isCollapsed(step)).length;
    const minutes = round.estimated_minutes;

    return (
        <div role="note" className="flex gap-3 rounded-card bg-fill px-5 py-4">
            <Scaling className="mt-0.5 shrink-0 text-fg-subtle" aria-hidden="true" />
            <div className="flex min-w-0 flex-1 flex-col gap-1">
                <p className="font-medium text-fg">Esta mudança foi grande demais para uma revisão confortável.</p>
                <p className="text-fg-muted">
                    {plural(count, 'passo', 'passos')} para revisar
                    {minutes !== null && <>, em cerca de {formatMinutes(minutes)}</>}. O limite deste repositório é de{' '}
                    {plural(limits.max_steps, 'passo', 'passos')} ou {formatMinutes(limits.max_minutes)}. Da próxima
                    vez, peça ao agente que entregue o trabalho em mudanças menores.
                </p>
            </div>
        </div>
    );
}

interface WorkplaceProps {
    review: Review;
    agent: string;
    destination: Destination | null;
    isOpen: boolean;
}

/** The session and the folder the batch goes to, or only the session when the reviewer takes it there. */
function Workplace({ review, agent, destination, isOpen }: WorkplaceProps) {
    const uncommitted = destination?.uncommitted_files.length ?? 0;

    return (
        <section aria-labelledby="workplace" className="flex flex-col gap-4">
            <h2 id="workplace" className="text-lg font-semibold text-fg">
                {destination ? 'Onde o agente trabalha' : 'Quem fez a mudança'}
            </h2>
            <dl className="flex flex-col gap-3 rounded-card bg-fill px-5 py-4">
                <div className="flex flex-col gap-0.5">
                    <dt className="flex items-center gap-2 text-sm text-fg-muted">
                        <Bot className="size-3.5" aria-hidden="true" />
                        Sessão
                    </dt>
                    <dd className="break-words text-fg" title={review.agent_session_id ?? undefined}>
                        {review.agent_session_id
                            ? `${agent}: ${review.session_match_reason ?? review.agent_session_id}`
                            : 'Nenhuma sessão vinculada'}
                    </dd>
                </div>
                {destination && (
                    <div className="flex flex-col gap-0.5">
                        <dt className="flex items-center gap-2 text-sm text-fg-muted">
                            <FolderGit2 className="size-3.5" aria-hidden="true" />
                            Pasta
                        </dt>
                        <dd className="font-mono text-code break-all text-fg">{destination.folder ?? 'Nenhuma'}</dd>
                    </div>
                )}
            </dl>

            {destination && !destination.folder && (
                <div role="alert" className="flex gap-3 rounded-card bg-warning-soft px-5 py-4">
                    <CircleAlert className="mt-0.5 shrink-0 text-warning" aria-hidden="true" />
                    <div className="flex min-w-0 flex-1 flex-col items-start gap-3">
                        <Prose
                            text={`A branch \`${destination.branch}\` não está em checkout${
                                destination.current_branch
                                    ? `: a pasta do repositório está em \`${destination.current_branch}\``
                                    : ''
                            }. O agente commita na branch em que a pasta está, então troque para ela antes de enviar.`}
                        />
                        <BaseButton size="sm" icon={<RotateCw />} onClick={() => router.reload()}>
                            Conferir de novo
                        </BaseButton>
                    </div>
                </div>
            )}

            {isOpen && destination && uncommitted > 0 && (
                <Notice
                    title={
                        uncommitted === 1
                            ? '1 arquivo já tem alterações sem commit.'
                            : `${uncommitted} arquivos já têm alterações sem commit.`
                    }
                >
                    <p className="text-fg-muted">O lote pede ao agente que não mexa nelas.</p>
                    <FileDisclosure files={destination.uncommitted_files} />
                </Notice>
            )}
        </section>
    );
}
