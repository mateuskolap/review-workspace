import { Head, Link, router, usePage } from '@inertiajs/react';
import { createResizableController, Resizable, ResizablePanel } from '@ui-sdk/react/resizable';
import {
    ArrowDownLeft,
    ArrowLeft,
    ArrowUpRight,
    BookOpen,
    ChevronDown,
    ChevronUp,
    EyeOff,
    Maximize2,
    MessageSquareText,
    Minimize2,
    MoveRight,
    Repeat,
    TriangleAlert,
    Undo2,
} from 'lucide-react';
import { type KeyboardEvent, useEffect, useRef, useState } from 'react';

import { cx } from '@/classes';
import AiColumn, { type Chat } from '@/components/AiColumn';
import BaseButton from '@/components/BaseButton';
import BaseButtonGroup, { BaseButtonGroupItem, BaseButtonGroupText } from '@/components/BaseButtonGroup';
import BaseField from '@/components/BaseField';
import BaseTextarea from '@/components/BaseTextarea';
import ConventionsDialog from '@/components/ConventionsDialog';
import ColumnHandle from '@/components/ColumnHandle';
import DependsOn from '@/components/DependsOn';
import DiffView from '@/components/DiffView';
import KeyboardKey from '@/components/KeyboardKey';
import ProgressBar from '@/components/ProgressBar';
import PatchOnlyPill from '@/components/PatchOnlyPill';
import Pill from '@/components/Pill';
import { toast } from '@/components/liquid-glass/glass-toast';
import RoundMenu from '@/components/RoundMenu';
import StepConventions from '@/components/StepConventions';
import StepExplanation from '@/components/StepExplanation';
import StepList from '@/components/StepList';
import SymbolLinks from '@/components/SymbolLinks';
import { decisions } from '@/decisions';
import { formatMinutes } from '@/format';
import { useAiModel } from '@/hooks/useAiModel';
import { useArrival } from '@/hooks/useArrival';
import { useChatMessages } from '@/hooks/useChatMessages';
import { type ChangeNavigation, useChangeNavigation } from '@/hooks/useChangeNavigation';
import { useFullscreen } from '@/hooks/useFullscreen';
import { useReviewEvents } from '@/hooks/useReviewEvents';
import { hasModifier, useShortcuts } from '@/hooks/useShortcuts';
import { useTimeSpent } from '@/hooks/useTimeSpent';
import { minutesOf } from '@/parts';
import { isPatchOnly, reviewTitle } from '@/reviews';
import { changeTypes, dependenciesOf, kindLabel, movedSummary, plural } from '@/steps';
import type {
    AgentModel,
    ChangeRequest,
    ConventionFinding,
    Decision,
    Dependencies,
    Explanation,
    FileView,
    Message,
    Review,
    ReviewRound,
    RoundPart,
    RoundSummary,
    Step,
    StepLink,
} from '@/types/models';

interface Props {
    review: Review;
    round: ReviewRound;
    /** All of the review's, the first one first. */
    rounds: RoundSummary[];
    steps: Step[];
    /** Empty when the round is a single script. */
    parts: RoundPart[];
    dependencies: Dependencies;
    step: Step;
    diff: string;
    /** The files the step changes, whole; null when they can't be read, as in a review of a patch. */
    files: FileView[] | null;
    /** The AI's explanation of the step, once ready. */
    explanation: Explanation | null;
    /** The rules of the reviewed repository the step breaks, found along with its explanation. */
    convention_findings: ConventionFinding[];
    /** The models the reviewer can pick for explanations, the agent's default first. */
    models: AgentModel[];
    change_request: ChangeRequest | null;
    /** The symbols that use this step's symbols, changed or not. */
    callers: StepLink[];
    /** The symbols this step's symbols use, changed or not. */
    callees: StepLink[];
    /** The chat about this step, oldest message first. */
    step_messages: Message[];
    /** The chat about the whole review, oldest message first. */
    review_messages: Message[];
}

type RequestKind = 'change' | 'revert';

/** The sizes the side columns start with; the code takes the rest. */
const columnSizes = { 'script-column': '20rem', 'ai-column': '22rem' } as const;

// Visits and decisions go out one at a time: a visit that starts before a decision is saved would show stale data...
let queue: Promise<void> = Promise.resolve();

function enqueue(work: () => Promise<void>): Promise<void> {
    queue = queue.then(work, work);

    return queue;
}

/** Whether the link that led here is to the chat about the whole review, as the ones in the history. */
function asksForReviewChat(url: string): boolean {
    return new URLSearchParams(url.split('?')[1]).get('chat') === 'review';
}

export default function Show({
    review,
    round,
    rounds,
    steps,
    parts,
    dependencies,
    step,
    diff,
    files,
    explanation,
    convention_findings,
    models,
    change_request,
    callers,
    callees,
    step_messages,
    review_messages,
}: Props) {
    const { url } = usePage();
    const isOpen = round.status === 'in_review';
    const index = steps.findIndex((candidate) => candidate.id === step.id);
    const title = reviewTitle(review);
    const isPatch = isPatchOnly(review);
    const stepUrl = (target: Step) => `/reviews/${review.id}/steps/${target.id}`;
    const used = dependenciesOf(step, steps, dependencies);

    const decided = steps.filter((candidate) => candidate.decision !== 'pending').length;
    const minutesLeft = minutesOf(steps.filter((candidate) => candidate.decision === 'pending'));
    const tally = (['approved', 'change_requested', 'doubt', 'revert_requested'] as const).map((decision) => ({
        decision,
        count: steps.filter((candidate) => candidate.decision === decision).length,
    }));

    useTimeSpent(isOpen ? `${stepUrl(step)}/time` : null);

    // The columns scroll on their own, so each new step starts at the top of its diff...
    const center = useRef<HTMLDivElement>(null);
    const [showCollapsed, setShowCollapsed] = useState(false);
    const [requestKind, setRequestKind] = useState<RequestKind | null>(null);
    const [requestText, setRequestText] = useState('');
    const [bodyError, setBodyError] = useState('');
    const [saving, setSaving] = useState(false);
    const [requesting, setRequesting] = useState(false);
    const [model, setModel] = useAiModel(models);
    const requestField = useRef<HTMLTextAreaElement>(null);
    const [isFullscreen, setFullscreen] = useFullscreen();
    const codeArea = useRef<HTMLDivElement>(null);
    const [chat, setChat] = useState<Chat>(() => (asksForReviewChat(url) ? 'review' : 'step'));
    const [sending, setSending] = useState(false);
    const composer = useRef<HTMLTextAreaElement>(null);
    const [columns] = useState(createResizableController);
    const [conventions, setConventions] = useState<{ open: boolean; path: string | null }>({ open: false, path: null });
    const live = useChatMessages();
    const isArriving = useArrival(step.explanation_status === 'generating', step.id);
    const changes = useChangeNavigation(codeArea, `${step.id}:${showCollapsed}`, isFullscreen);

    useEffect(() => {
        setShowCollapsed(false);
        setRequestKind(null);
        center.current?.scrollTo({ top: 0 });
    }, [step.id]);

    useEffect(() => {
        if (requestKind) {
            requestField.current?.focus();
        }
    }, [requestKind]);

    // Keys can come faster than the page loads, so moving by one counts from the step already asked for...
    const destination = useRef<number | null>(null);

    function stepFrom(offset: number): Step | undefined {
        return steps[steps.findIndex((candidate) => candidate.id === (destination.current ?? step.id)) + offset];
    }

    function go(target: Step | undefined): void {
        if (!target || target.id === (destination.current ?? step.id)) {
            return;
        }

        destination.current = target.id;

        void enqueue(
            () =>
                new Promise((resolve) =>
                    router.visit(stepUrl(target), {
                        preserveScroll: true,
                        preserveState: true,
                        onFinish: () => {
                            destination.current = destination.current === target.id ? null : destination.current;
                            resolve();
                        },
                    }),
                ),
        );
    }

    function goToNextPending(): void {
        const after = steps.slice(index + 1);
        const before = steps.slice(0, Math.max(index, 0));
        const next = [...after, ...before].find((candidate) => candidate.decision === 'pending');

        if (next) {
            go(next);

            return;
        }

        toast.info('Não há passos pendentes.', { id: 'no-pending-steps' });
    }

    function decide(decision: Decision, body?: string): Promise<boolean> {
        if (!isOpen) {
            return Promise.resolve(false);
        }

        return new Promise((resolve) => {
            void enqueue(
                () =>
                    new Promise<void>((done) => {
                        setSaving(true);
                        router.put(
                            `${stepUrl(step)}/decision`,
                            body === undefined ? { decision } : { decision, body },
                            {
                                preserveScroll: true,
                                preserveState: true,
                                onSuccess: () => resolve(true),
                                onError: (errors) => {
                                    setBodyError(errors.body ?? '');
                                    resolve(false);
                                },
                                onFinish: () => {
                                    setSaving(false);
                                    done();
                                },
                            },
                        );
                    }),
            );
        });
    }

    // Explanations change in the background; each change reads the steps again, in line with the visits. Changes
    // that pile up while a read waits its turn are covered by that one read...
    const refreshQueued = useRef(false);

    function refresh(): void {
        if (refreshQueued.current) {
            return;
        }

        refreshQueued.current = true;

        void enqueue(
            () =>
                new Promise((resolve) => {
                    refreshQueued.current = false;
                    router.reload({
                        only: [
                            'round',
                            'rounds',
                            'steps',
                            'parts',
                            'step',
                            'explanation',
                            'convention_findings',
                            'step_messages',
                            'review_messages',
                        ],
                        onFinish: () => resolve(),
                    });
                }),
        );
    }

    // An answer arrives whole at each change, so it goes straight to the screen; the page reads the rest again...
    useReviewEvents(review.id, (event) => {
        if (event.type === 'message') {
            live.receive(event.message);
        }

        if (event.type !== 'message' || event.message.status !== 'generating') {
            refresh();
        }
    });

    const canExplain = isOpen && step.kind !== 'generated' && step.kind !== 'moved';

    function requestExplanation(): void {
        if (!canExplain || step.explanation_status === 'generating') {
            return;
        }

        void enqueue(
            () =>
                new Promise((resolve) => {
                    setRequesting(true);
                    router.post(
                        `${stepUrl(step)}/explanation`,
                        { model },
                        {
                            preserveScroll: true,
                            preserveState: true,
                            onError: (errors) => toast.error(errors.model ?? 'Não foi possível pedir a explicação.'),
                            onFinish: () => {
                                setRequesting(false);
                                resolve();
                            },
                        },
                    );
                }),
        );
    }

    function openChat(target: Chat): void {
        setFullscreen(false);
        setChat(target);
        composer.current?.focus();
    }

    function ask(question: string): Promise<boolean> {
        const url = chat === 'step' ? `${stepUrl(step)}/messages` : `/reviews/${review.id}/messages`;

        return new Promise((resolve) => {
            void enqueue(
                () =>
                    new Promise<void>((done) => {
                        setSending(true);
                        router.post(
                            url,
                            { content: question, model },
                            {
                                preserveScroll: true,
                                preserveState: true,
                                onSuccess: () => resolve(true),
                                onError: (errors) =>
                                    toast.error(
                                        errors.content ?? errors.model ?? 'Não foi possível enviar a pergunta.',
                                    ),
                                onFinish: () => {
                                    setSending(false);
                                    resolve(false);
                                    done();
                                },
                            },
                        );
                    }),
            );
        });
    }

    /** The key asks only for what is missing; a ready explanation is made again by its button, on purpose. */
    function explainByKey(): void {
        if (step.explanation_status === 'ready') {
            toast.info('Este passo já tem explicação. Use “Explicar de novo” para gerar outra.', {
                id: 'explanation-ready',
            });

            return;
        }

        requestExplanation();
    }

    /** Picking the decision that is already set takes it back. */
    function toggle(decision: Decision): void {
        void decide(step.decision === decision ? 'pending' : decision);
    }

    // The text of a request is written in a panel docked under the diff, so the code stays in view while typing...
    function openRequest(kind: RequestKind): void {
        if (!isOpen) {
            return;
        }

        if (requestKind !== kind) {
            setRequestText(change_request?.kind === kind ? (change_request.body ?? '') : '');
            setBodyError('');
            setRequestKind(kind);
        } else {
            requestField.current?.focus();
        }
    }

    async function submitRequest(): Promise<void> {
        if (requestKind === 'change' && requestText.trim() === '') {
            setBodyError('Descreva a alteração que você quer.');

            return;
        }

        const decision = requestKind === 'change' ? 'change_requested' : 'revert_requested';

        if (await decide(decision, requestText)) {
            setRequestKind(null);
        }
    }

    function onRequestKeyDown(event: KeyboardEvent<HTMLFormElement>): void {
        if (event.key === 'Escape') {
            event.preventDefault();
            setRequestKind(null);
        } else if (event.key === 'Enter' && hasModifier(event)) {
            event.preventDefault();
            void submitRequest();
        }
    }

    const actions = [
        { decision: 'approved' as const, key: 'a', label: 'Aprovar', run: () => toggle('approved') },
        { decision: 'change_requested' as const, key: 'c', label: 'Pedir alteração', run: () => openRequest('change') },
        { decision: 'doubt' as const, key: 'd', label: 'Dúvida', run: () => toggle('doubt') },
        { decision: 'revert_requested' as const, key: 'r', label: 'Pedir reversão', run: () => openRequest('revert') },
    ];

    useShortcuts([
        { key: 'j', description: 'Ir para o próximo passo', handler: () => go(stepFrom(1)) },
        { key: 'k', description: 'Voltar ao passo anterior', handler: () => go(stepFrom(-1)) },
        { key: 'u', description: 'Ir para o próximo passo pendente', handler: goToNextPending },
        { key: 'a', description: 'Aprovar o passo', handler: () => toggle('approved') },
        { key: 'c', description: 'Pedir uma alteração', handler: () => openRequest('change') },
        { key: 'd', description: 'Marcar dúvida ou adiar', handler: () => toggle('doubt') },
        { key: 'r', description: 'Pedir a reversão', handler: () => openRequest('revert') },
        { key: 'e', description: 'Pedir à IA a explicação do passo', handler: explainByKey },
        { key: '/', description: 'Escrever no chat do passo', handler: () => openChat('step') },
        {
            key: 'g',
            description: 'Alternar entre o chat da revisão e o do passo',
            handler: () => (chat === 'review' && !isFullscreen ? setChat('step') : openChat('review')),
        },
        { key: 'n', description: 'Ir para a próxima mudança do passo', handler: changes.next },
        { key: 'p', description: 'Voltar à mudança anterior do passo', handler: changes.previous },
        { key: 'f', description: 'Ver o código em tela cheia', handler: () => setFullscreen(!isFullscreen) },
        // Registered only while it has something to close, so Esc keeps its meaning everywhere else...
        ...(isFullscreen
            ? [{ key: 'Escape', description: 'Sair da tela cheia', handler: () => setFullscreen(false) }]
            : []),
    ]);

    const stepNavigation = (
        <BaseButtonGroup size="sm" aria-label="Passos">
            <BaseButtonGroupItem
                aria-label="Passo anterior"
                title="Passo anterior (k)"
                disabled={index <= 0}
                onClick={() => go(steps[index - 1])}
            >
                <ChevronUp />
            </BaseButtonGroupItem>
            <BaseButtonGroupText className="min-w-24 text-center text-fg-muted tabular-nums">
                Passo {step.position} de {steps.length}
            </BaseButtonGroupText>
            <BaseButtonGroupItem
                aria-label="Próximo passo"
                title="Próximo passo (j)"
                disabled={index >= steps.length - 1}
                onClick={() => go(steps[index + 1])}
            >
                <ChevronDown />
            </BaseButtonGroupItem>
        </BaseButtonGroup>
    );

    const fullscreenToggle = (
        <BaseButton
            variant="ghost"
            size="sm"
            icon={isFullscreen ? <Minimize2 /> : <Maximize2 />}
            aria-label={isFullscreen ? 'Sair da tela cheia' : 'Ver o código em tela cheia'}
            aria-pressed={isFullscreen}
            title={isFullscreen ? 'Sair da tela cheia (f ou Esc)' : 'Tela cheia (f)'}
            onClick={() => setFullscreen(!isFullscreen)}
        />
    );

    const code =
        step.kind === 'generated' && !showCollapsed ? (
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-card bg-fill px-5 py-4">
                <p className="text-fg-muted">
                    Arquivo gerado, com {plural(step.lines_changed, 'linha alterada', 'linhas alteradas')}.
                </p>
                <BaseButton onClick={() => setShowCollapsed(true)}>Mostrar o diff</BaseButton>
            </div>
        ) : step.kind === 'moved' && !showCollapsed ? (
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-card bg-fill px-5 py-4">
                <p className="flex min-w-0 items-center gap-3 break-all text-fg-muted">
                    <MoveRight className="shrink-0" aria-hidden="true" />
                    {movedSummary(step)}
                </p>
                <BaseButton onClick={() => setShowCollapsed(true)}>Mostrar o diff</BaseButton>
            </div>
        ) : (
            <DiffView
                diff={diff}
                files={files}
                filePath={step.file_path}
                language={step.language}
                fill={isFullscreen}
            />
        );

    const change = changeTypes[step.change_type];

    return (
        <>
            <Head title={`${step.symbol_name ?? step.file_path} · ${title}`} />

            {/* Positioned and clipped on purpose: the screen-reader-only texts are absolutely positioned, and without a
                positioned ancestor each one stretches the page to where it sits in its scrolling column... */}
            <div className="relative flex h-full min-w-0 flex-col overflow-hidden transition-[margin] duration-200 ease-out sidebar-closed:-ml-12">
                <header className="flex h-14 shrink-0 items-center gap-4 border-b border-border px-4 transition-[padding] duration-200 ease-out sidebar-closed:pl-16">
                    <Link
                        href={`/reviews/${review.id}`}
                        className="flex shrink-0 items-center gap-1.5 rounded-md text-fg-muted hover:text-fg"
                        title="Voltar à visão geral da revisão"
                    >
                        <ArrowLeft aria-hidden="true" />
                        Visão geral
                    </Link>
                    <h1 className="min-w-0 truncate font-semibold tracking-tight text-fg" title={title}>
                        {title}
                    </h1>
                    {isPatch && <PatchOnlyPill />}
                    <RoundMenu reviewId={review.id} round={round} rounds={rounds} />

                    {/* The glass merges bodies that sit close, hidden or not: under the full-screen bar, this group
                        would bleed into the bar's own... */}
                    {!isFullscreen && (
                        <div className="ml-auto flex shrink-0 items-center gap-3">
                            <BaseButton
                                variant="ghost"
                                size="sm"
                                icon={<BookOpen />}
                                title="Ler as skills e as instruções do repositório revisado"
                                onClick={() => setConventions({ open: true, path: null })}
                            >
                                Skills
                            </BaseButton>
                            {stepNavigation}
                            {(isOpen ? decided === steps.length : round.status === 'batch_sent') && (
                                <BaseButton
                                    variant={isOpen ? 'primary' : 'secondary'}
                                    size="sm"
                                    href={`/reviews/${review.id}/batch?round=${round.number}`}
                                >
                                    {isOpen ? 'Fechar a rodada' : 'Ver o lote'}
                                </BaseButton>
                            )}
                        </div>
                    )}
                </header>

                {/* The handles answer to the pointer by position, so under the full-screen code they are off... */}
                <Resizable
                    autoSaveId="step-columns"
                    controller={columns}
                    disabled={isFullscreen}
                    className="min-h-0 flex-1"
                >
                    <ResizablePanel
                        id="script-column"
                        defaultSize={columnSizes['script-column']}
                        minSize="15rem"
                        maxSize="36rem"
                        className="flex flex-col"
                    >
                        <section aria-labelledby="script-title" className="flex min-h-0 flex-1 flex-col">
                            <div className="flex shrink-0 flex-col gap-3 border-b border-border px-4 py-4">
                                <div className="flex items-baseline justify-between gap-3">
                                    <h2 id="script-title" className="font-semibold text-fg">
                                        Roteiro
                                    </h2>
                                    <p className="text-fg-muted tabular-nums">
                                        {decided} de {steps.length} decididos
                                    </p>
                                </div>
                                <ProgressBar label="Progresso da rodada" value={decided} total={steps.length} />
                                <ul className="flex flex-wrap gap-x-4 gap-y-1 text-fg-muted">
                                    {tally.map(({ decision, count }) => {
                                        const style = decisions[decision];

                                        return (
                                            <li
                                                key={decision}
                                                className="flex items-center gap-1.5"
                                                title={style.label}
                                            >
                                                <style.icon className={style.text} aria-hidden="true" />
                                                <span className="tabular-nums">{count}</span>
                                                <span className="sr-only">{style.label}</span>
                                            </li>
                                        );
                                    })}
                                    {isOpen && minutesLeft !== null && (
                                        <li
                                            className="ml-auto tabular-nums"
                                            title="Tempo estimado para os passos pendentes"
                                        >
                                            <span className="sr-only">Faltam cerca de </span>~
                                            {formatMinutes(minutesLeft)}
                                        </li>
                                    )}
                                </ul>
                            </div>
                            <div className="min-h-0 flex-1 overflow-y-auto">
                                <StepList
                                    reviewId={review.id}
                                    steps={steps}
                                    parts={parts}
                                    isNaming={round.titles_status === 'generating'}
                                    dependencies={dependencies}
                                    currentId={step.id}
                                />
                            </div>
                        </section>
                    </ResizablePanel>

                    <ColumnHandle
                        label="Largura do roteiro"
                        onReset={() => columns.resize('script-column', columnSizes['script-column'])}
                    />

                    <ResizablePanel id="code-column" minSize="24rem" className="flex flex-col">
                        <section
                            aria-labelledby="step-title"
                            className={
                                isFullscreen
                                    ? 'fixed inset-0 z-30 flex flex-col bg-canvas'
                                    : 'flex min-h-0 flex-1 flex-col'
                            }
                        >
                            {isFullscreen ? (
                                <>
                                    <div className="flex h-14 shrink-0 items-center gap-4 border-b border-border px-4">
                                        <div className="flex min-w-0 flex-1 items-baseline gap-3">
                                            <h2
                                                id="step-title"
                                                className="truncate font-mono font-semibold text-fg"
                                                title={step.symbol_name ?? step.file_path}
                                            >
                                                {step.symbol_name ?? step.file_path}
                                            </h2>
                                            {step.symbol_name && (
                                                <p
                                                    className="truncate font-mono text-code text-fg-muted"
                                                    title={step.file_path}
                                                >
                                                    {step.file_path}
                                                </p>
                                            )}
                                        </div>
                                        <BaseButtonGroup
                                            size="sm"
                                            aria-label="Decisão sobre o passo"
                                            disabled={!isOpen}
                                        >
                                            {actions.map((action) => {
                                                const style = decisions[action.decision];
                                                const isPicked = step.decision === action.decision;

                                                return (
                                                    <BaseButtonGroupItem
                                                        key={action.decision}
                                                        aria-label={action.label}
                                                        aria-pressed={isPicked}
                                                        title={`${action.label} (${action.key})`}
                                                        className={cx(isPicked && style.active)}
                                                        onClick={action.run}
                                                    >
                                                        <style.icon className={style.text} aria-hidden="true" />
                                                    </BaseButtonGroupItem>
                                                );
                                            })}
                                        </BaseButtonGroup>
                                        <ChangeControls changes={changes} />
                                        {stepNavigation}
                                        {fullscreenToggle}
                                    </div>
                                    <div ref={codeArea} className="min-h-0 flex-1 overflow-y-auto p-4">
                                        {code}
                                    </div>
                                </>
                            ) : (
                                <div ref={center} className="flex min-h-0 flex-1 flex-col overflow-y-auto">
                                    <div className="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-5 px-8 py-6">
                                        <div className="flex flex-col gap-3">
                                            <div className="flex flex-wrap items-center gap-3">
                                                <Pill tone={change.tone}>
                                                    <change.icon aria-hidden="true" />
                                                    {change.label}
                                                </Pill>
                                                <Pill className="font-normal">{kindLabel(step)}</Pill>
                                                <span className="text-fg-muted tabular-nums">
                                                    {plural(step.lines_changed, 'linha alterada', 'linhas alteradas')}
                                                </span>
                                                <DependsOn reviewId={review.id} used={used} />
                                                {/* The code still using a removed symbol has an alert of its own below... */}
                                                {step.change_type !== 'deleted' && (
                                                    <SymbolLinks
                                                        reviewId={review.id}
                                                        label="Quem chama"
                                                        icon={ArrowDownLeft}
                                                        links={callers}
                                                        steps={steps}
                                                    />
                                                )}
                                                <SymbolLinks
                                                    reviewId={review.id}
                                                    label="Quem é chamado"
                                                    icon={ArrowUpRight}
                                                    links={callees}
                                                    steps={steps}
                                                />
                                                {isPatch && step.change_type !== 'deleted' && <CallersOutsidePatch />}
                                            </div>
                                            <h2
                                                id="step-title"
                                                className="font-mono text-xl font-semibold break-all text-fg"
                                            >
                                                {step.symbol_name ?? step.file_path}
                                            </h2>
                                            {step.symbol_name && (
                                                <p className="font-mono text-code break-all text-fg-muted">
                                                    {step.file_path}
                                                </p>
                                            )}
                                        </div>

                                        {/* With little room the actions keep their icon and key, and get their words back as it grows. */}
                                        <div className="@container flex flex-wrap items-center gap-2">
                                            <BaseButtonGroup aria-label="Decisão sobre o passo" disabled={!isOpen}>
                                                {actions.map((action) => {
                                                    const style = decisions[action.decision];
                                                    const isPicked = step.decision === action.decision;

                                                    return (
                                                        <BaseButtonGroupItem
                                                            key={action.decision}
                                                            aria-label={action.label}
                                                            aria-pressed={isPicked}
                                                            title={`${action.label} (${action.key})`}
                                                            className={cx(isPicked && style.active)}
                                                            onClick={action.run}
                                                        >
                                                            <style.icon className={style.text} aria-hidden="true" />
                                                            <span className="hidden @lg:inline">{action.label}</span>
                                                            <KeyboardKey className="@lg:hidden @2xl:inline-flex">
                                                                {action.key}
                                                            </KeyboardKey>
                                                        </BaseButtonGroupItem>
                                                    );
                                                })}
                                            </BaseButtonGroup>
                                            {step.decision !== 'pending' && (
                                                // Only its icon, as small as the others: a wider one would wrap the row, and
                                                // every decision would push the code down...
                                                <BaseButton
                                                    variant="ghost"
                                                    size="sm"
                                                    icon={<Undo2 />}
                                                    disabled={!isOpen}
                                                    aria-label="Desfazer a decisão"
                                                    title="Desfazer: voltar o passo para pendente"
                                                    onClick={() => void decide('pending')}
                                                />
                                            )}
                                            <div className="ml-auto flex items-center gap-2">
                                                <ChangeControls changes={changes} />
                                                {fullscreenToggle}
                                            </div>
                                        </div>

                                        {change_request && (
                                            <div
                                                className={cx(
                                                    'flex gap-3 rounded-card px-5 py-4',
                                                    decisions[step.decision].active,
                                                )}
                                            >
                                                <MessageSquareText
                                                    className="mt-0.5 shrink-0 text-fg-muted"
                                                    aria-hidden="true"
                                                />
                                                <div className="flex min-w-0 flex-1 flex-col gap-1">
                                                    <p className="font-medium text-fg">
                                                        {change_request.kind === 'change'
                                                            ? 'Alteração pedida'
                                                            : 'Reversão pedida'}
                                                    </p>
                                                    {change_request.body ? (
                                                        <p className="break-words whitespace-pre-wrap text-fg">
                                                            {change_request.body}
                                                        </p>
                                                    ) : (
                                                        <p className="text-fg-muted">Sem observações.</p>
                                                    )}
                                                </div>
                                            </div>
                                        )}

                                        {step.kind === 'cycle_group' && (
                                            <div className="flex gap-3 rounded-card bg-fill px-5 py-4">
                                                <Repeat className="mt-0.5 shrink-0 text-fg-muted" aria-hidden="true" />
                                                <div className="flex min-w-0 flex-1 flex-col gap-1">
                                                    <p className="font-medium text-fg">
                                                        Símbolos que dependem uns dos outros
                                                    </p>
                                                    <p className="text-fg-muted">
                                                        Eles se usam entre si, direta ou indiretamente, então nenhum
                                                        pode ser revisado antes dos outros. Por isso formam um único
                                                        passo.
                                                    </p>
                                                </div>
                                            </div>
                                        )}

                                        {step.change_type === 'deleted' && callers.length > 0 && (
                                            <RemainingReferences reviewId={review.id} callers={callers} steps={steps} />
                                        )}

                                        {isPatch && step.change_type === 'deleted' && <NoReferenceSearch />}

                                        {step.kind === 'symbol' &&
                                            (step.previous_file_path || step.previous_symbol_name) && (
                                                <div className="flex gap-3 rounded-card bg-fill px-5 py-4">
                                                    <MoveRight
                                                        className="mt-0.5 shrink-0 text-fg-muted"
                                                        aria-hidden="true"
                                                    />
                                                    <div className="flex min-w-0 flex-1 flex-col gap-1">
                                                        <p className="font-medium text-fg">Também mudou de lugar</p>
                                                        <p className="break-all text-fg-muted">
                                                            Antes estava
                                                            {step.previous_symbol_name && (
                                                                <>
                                                                    {' '}
                                                                    como{' '}
                                                                    <code className="font-mono text-code text-fg">
                                                                        {step.previous_symbol_name}
                                                                    </code>
                                                                </>
                                                            )}{' '}
                                                            em{' '}
                                                            <code className="font-mono text-code text-fg">
                                                                {step.previous_file_path ?? step.file_path}
                                                            </code>
                                                            . O diff compara a versão antiga com a nova.
                                                        </p>
                                                    </div>
                                                </div>
                                            )}

                                        {/* A single file scrolls in the height left under the rest, which changes with the step and
                                            its decision; the column only scrolls when that is too little to read in... */}
                                        <div
                                            ref={codeArea}
                                            className={cx(files?.length === 1 && 'flex min-h-64 flex-[1_1_0] flex-col')}
                                        >
                                            {code}
                                        </div>
                                    </div>
                                </div>
                            )}

                            {requestKind && (
                                <form
                                    className="flex shrink-0 flex-col gap-3 border-t border-border px-8 py-4"
                                    onSubmit={(event) => {
                                        event.preventDefault();
                                        void submitRequest();
                                    }}
                                    onKeyDown={onRequestKeyDown}
                                >
                                    <div className="mx-auto flex w-full max-w-5xl flex-col gap-3">
                                        <BaseField
                                            label={
                                                requestKind === 'revert'
                                                    ? 'Pedir reversão (motivo opcional)'
                                                    : 'Pedir alteração'
                                            }
                                            error={bodyError || undefined}
                                        >
                                            {(control) => (
                                                <BaseTextarea
                                                    {...control}
                                                    ref={requestField}
                                                    value={requestText}
                                                    onChange={setRequestText}
                                                    rows={3}
                                                    placeholder={
                                                        requestKind === 'revert'
                                                            ? 'Por exemplo: esta função não é necessária.'
                                                            : 'Por exemplo: devolva um Result em vez de usar unwrap.'
                                                    }
                                                />
                                            )}
                                        </BaseField>
                                        <div className="flex items-center justify-end gap-2">
                                            <span className="mr-auto flex items-center gap-1.5 text-fg-subtle">
                                                <KeyboardKey>Ctrl</KeyboardKey>
                                                <KeyboardKey>Enter</KeyboardKey> salva <KeyboardKey>Esc</KeyboardKey>{' '}
                                                cancela
                                            </span>
                                            <BaseButton onClick={() => setRequestKind(null)}>Cancelar</BaseButton>
                                            <BaseButton type="submit" variant="primary" disabled={saving}>
                                                Salvar pedido
                                            </BaseButton>
                                        </div>
                                    </div>
                                </form>
                            )}
                        </section>
                    </ResizablePanel>

                    <ColumnHandle
                        label="Largura da coluna da IA"
                        onReset={() => columns.resize('ai-column', columnSizes['ai-column'])}
                    />

                    <ResizablePanel
                        id="ai-column"
                        defaultSize={columnSizes['ai-column']}
                        minSize="16rem"
                        maxSize="48rem"
                        className="flex flex-col"
                    >
                        <AiColumn
                            chat={chat}
                            onChatChange={setChat}
                            stepId={step.id}
                            messages={live.merge(chat === 'step' ? step_messages : review_messages)}
                            models={models}
                            model={model}
                            onModelChange={setModel}
                            canAsk={isOpen}
                            sending={sending}
                            onAsk={ask}
                            composer={composer}
                        >
                            {step.explanation_status === 'ready' && explanation && (
                                <StepConventions
                                    findings={convention_findings}
                                    applied={explanation.conventions}
                                    isArriving={isArriving}
                                    onOpen={(path) => setConventions({ open: true, path })}
                                />
                            )}
                            <StepExplanation
                                step={step}
                                explanation={explanation}
                                models={models}
                                canRequest={canExplain}
                                requesting={requesting}
                                isArriving={isArriving}
                                onRequest={requestExplanation}
                            />
                        </AiColumn>
                    </ResizablePanel>
                </Resizable>
            </div>

            <ConventionsDialog
                reviewId={review.id}
                open={conventions.open}
                onOpenChange={(open) => setConventions((current) => ({ ...current, open }))}
                path={conventions.path}
                applied={explanation?.conventions ?? []}
                branch={isPatch ? review.repository?.default_branch : null}
            />
        </>
    );
}

/** Moves through the step's changes; it stays out of the way when the step has a single one. */
function ChangeControls({ changes }: { changes: ChangeNavigation }) {
    if (changes.total < 2) {
        return null;
    }

    return (
        <BaseButtonGroup size="sm" aria-label="Mudanças do passo">
            <BaseButtonGroupItem
                aria-label="Mudança anterior"
                title="Mudança anterior (p)"
                disabled={changes.current <= 0}
                onClick={changes.previous}
            >
                <ChevronUp />
            </BaseButtonGroupItem>
            <BaseButtonGroupText className="min-w-28 text-center text-fg-muted tabular-nums">
                Mudança {changes.current + 1} de {changes.total}
            </BaseButtonGroupText>
            <BaseButtonGroupItem
                aria-label="Próxima mudança"
                title="Próxima mudança (n)"
                disabled={changes.current >= changes.total - 1}
                onClick={changes.next}
            >
                <ChevronDown />
            </BaseButtonGroupItem>
        </BaseButtonGroup>
    );
}

/** Stands where the callers from the rest of the project would be, as a patch says nothing about them. */
function CallersOutsidePatch() {
    const reason = 'O patch não traz o resto do projeto, então quem usa este símbolo fora dele não aparece';

    return (
        <span
            title={reason}
            className="inline-flex shrink-0 cursor-not-allowed items-center gap-1.5 rounded-full border border-dashed border-border-strong px-2.5 py-0.5 text-sm font-medium text-fg-subtle [&_svg]:size-3.5 [&_svg]:shrink-0"
        >
            <EyeOff aria-hidden="true" />
            Quem chama fora do patch
            <span className="sr-only">: indisponível. {reason}.</span>
        </span>
    );
}

/** Stands where the search for what still uses a removed symbol would be. */
function NoReferenceSearch() {
    return (
        <div
            role="note"
            className="flex gap-3 rounded-card border border-dashed border-border-strong px-5 py-4 text-fg-muted"
        >
            <EyeOff className="mt-0.5 shrink-0 text-fg-subtle" aria-hidden="true" />
            <div className="flex min-w-0 flex-1 flex-col gap-1">
                <p className="font-medium">Busca por referências restantes indisponível</p>
                <p>
                    O patch não traz o resto do projeto. Antes de aprovar, confira se nada fora dele ainda usa este
                    símbolo.
                </p>
            </div>
        </div>
    );
}

interface RemainingReferencesProps {
    reviewId: number;
    callers: StepLink[];
    steps: Step[];
}

/** The code that still refers to a removed symbol, after the change: each place, leading to its step when it has one. */
function RemainingReferences({ reviewId, callers, steps }: RemainingReferencesProps) {
    const positions = new Map(steps.map((candidate) => [candidate.id, candidate.position]));

    return (
        <div role="alert" className="flex gap-3 rounded-card bg-warning-soft px-5 py-4">
            <TriangleAlert className="mt-0.5 shrink-0 text-warning" aria-hidden="true" />
            <div className="flex min-w-0 flex-1 flex-col gap-2">
                <div className="flex flex-col gap-1">
                    <p className="font-medium text-fg">
                        Este símbolo foi removido, mas ainda é usado em {plural(callers.length, 'lugar', 'lugares')}
                    </p>
                    <p className="text-fg-muted">
                        O código depois da mudança ainda se refere a ele. A busca é por nome e imports, então confira
                        cada local.
                    </p>
                </div>
                <ul className="flex flex-col gap-1">
                    {callers.map((caller) => {
                        const position =
                            caller.linked_step_id === null ? undefined : positions.get(caller.linked_step_id);
                        const content = (
                            <>
                                <span className="font-medium text-fg">{caller.symbol_name}</span>
                                <span className="text-fg-muted">
                                    {caller.file_path}:{caller.line}
                                </span>
                                {position !== undefined && <span className="text-accent">passo {position}</span>}
                            </>
                        );

                        return (
                            <li
                                key={caller.id}
                                className="flex flex-wrap items-baseline gap-x-3 font-mono text-code break-all"
                            >
                                {caller.linked_step_id === null ? (
                                    content
                                ) : (
                                    <Link
                                        href={`/reviews/${reviewId}/steps/${caller.linked_step_id}`}
                                        preserveScroll
                                        preserveState
                                        className="flex flex-wrap items-baseline gap-x-3 rounded-md hover:underline"
                                    >
                                        {content}
                                    </Link>
                                )}
                            </li>
                        );
                    })}
                </ul>
            </div>
        </div>
    );
}
