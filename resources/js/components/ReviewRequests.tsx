import { Link, router } from '@inertiajs/react';
import {
    CircleAlert,
    CircleCheck,
    CircleDashed,
    CircleX,
    ListChecks,
    MinusCircle,
    type LucideIcon,
} from 'lucide-react';
import { useState } from 'react';

import BaseButton from '@/components/BaseButton';
import BaseSelect from '@/components/BaseSelect';
import { GroupedList, GroupedListItem } from '@/components/GroupedList';
import { toast } from '@/components/liquid-glass/glass-toast';
import Pill, { type PillTone } from '@/components/Pill';
import Prose from '@/components/Prose';
import Working from '@/components/Working';
import { cx } from '@/classes';
import { useAiModel } from '@/hooks/useAiModel';
import { useArrival } from '@/hooks/useArrival';
import { plural } from '@/steps';
import type { AgentModel, AskedRequest, ChangeRequest, ReviewRound, Step } from '@/types/models';

type Status = ChangeRequest['status'];
type Ruling = Exclude<Status, 'pending' | 'sent'>;

const statuses: Record<Status, { label: string; tone: PillTone; icon: LucideIcon }> = {
    pending: { label: 'Não enviado', tone: 'neutral', icon: CircleDashed },
    sent: { label: 'Sem avaliação', tone: 'neutral', icon: CircleDashed },
    addressed: { label: 'Atendido', tone: 'success', icon: CircleCheck },
    not_addressed: { label: 'Não atendido', tone: 'danger', icon: CircleX },
    dismissed: { label: 'Dispensado', tone: 'neutral', icon: MinusCircle },
};

/** What the reviewer can say about a request, for each thing it may be now. */
const rulings: Record<Status, { status: Ruling; label: string }[]> = {
    pending: [],
    sent: [
        { status: 'addressed', label: 'Marcar como atendido' },
        { status: 'not_addressed', label: 'Marcar como não atendido' },
        { status: 'dismissed', label: 'Dispensar' },
    ],
    addressed: [{ status: 'not_addressed', label: 'Marcar como não atendido' }],
    not_addressed: [
        { status: 'addressed', label: 'Marcar como atendido' },
        { status: 'dismissed', label: 'Dispensar' },
    ],
    dismissed: [{ status: 'not_addressed', label: 'Cobrar de novo' }],
};

interface Props {
    reviewId: number;
    round: ReviewRound;
    requests: AskedRequest[];
    /** The round's steps, where the answers are. */
    steps: Step[];
    models: AgentModel[];
    /** Whether the round is the one going on, so the reviewer can still say what became of the requests. */
    isCurrent: boolean;
}

/** What became of what was asked for: the AI's opinion on each request, and the reviewer's last word. */
export default function ReviewRequests({ reviewId, round, requests, steps, models, isCurrent }: Props) {
    const [model, setModel] = useAiModel(models);
    const [isBusy, setBusy] = useState(false);

    // The round that sent them has no answer yet; the one after it does...
    const isAnswer = round.evaluation_status !== null && round.status !== 'batch_sent';
    const isWaiting = round.evaluation_status === 'generating';
    const isArriving = useArrival(isWaiting, round.id);
    const canRule = isCurrent && !isWaiting && (round.status === 'in_review' || round.status === 'batch_sent');
    const canEvaluate = isCurrent && isAnswer && !isWaiting && round.status === 'in_review';
    const unmet = requests.filter((request) => request.status === 'not_addressed').length;
    const evaluated = requests.find((request) => request.evaluation)?.evaluation;
    const labelOf = (id: string) => models.find((candidate) => candidate.id === id)?.label ?? id;

    const visit = {
        preserveScroll: true,
        preserveState: true,
        onStart: () => setBusy(true),
        onError: (errors: Record<string, string>) =>
            toast.error(Object.values(errors)[0] ?? 'Não foi possível salvar.'),
        onFinish: () => setBusy(false),
    };

    return (
        <section aria-labelledby="earlier-requests" className="flex flex-col gap-4">
            <div className="flex flex-col gap-1">
                <h2 id="earlier-requests" className="text-lg font-semibold text-fg">
                    {isAnswer ? 'Pedidos das rodadas anteriores' : 'Pedidos do lote'}
                </h2>
                {!isWaiting && isAnswer && (
                    <p className="text-fg-muted" role="status">
                        {evaluated && `Avaliados com ${labelOf(evaluated.model)}. `}
                        {unmet > 0
                            ? `${plural(unmet, 'não atendido volta', 'não atendidos voltam')} no lote desta rodada.`
                            : requests.some((request) => request.status === 'sent')
                              ? 'Diga o que foi atendido, ou peça a avaliação de novo.'
                              : 'Nada ficou por atender.'}
                    </p>
                )}
            </div>

            {isWaiting ? (
                <Working
                    card
                    icon={ListChecks}
                    title="Avaliando os pedidos"
                    description="Conferindo se cada um foi atendido."
                    outline={requests.slice(0, 3).map(() => ['w-2/5', 'w-11/12'])}
                />
            ) : (
                <GroupedList className={cx(isArriving && 'arrive sheen')}>
                    {requests.map((request) => (
                        <GroupedListItem key={request.id} className="flex flex-col gap-2 px-4 py-3">
                            <Request reviewId={reviewId} request={request} steps={steps} isAnswer={isAnswer} />
                            {canRule && (
                                <div className="flex flex-wrap gap-2">
                                    {rulings[request.status]
                                        // Without a new round, all there is to say is whether it is still wanted...
                                        .filter(
                                            (ruling) =>
                                                isAnswer ||
                                                ruling.status === 'dismissed' ||
                                                request.status === 'dismissed',
                                        )
                                        .map((ruling) => (
                                            <BaseButton
                                                key={ruling.status}
                                                size="sm"
                                                disabled={isBusy}
                                                onClick={() =>
                                                    router.put(
                                                        `/reviews/${reviewId}/change-requests/${request.id}`,
                                                        { status: ruling.status },
                                                        visit,
                                                    )
                                                }
                                            >
                                                {ruling.label}
                                            </BaseButton>
                                        ))}
                                </div>
                            )}
                        </GroupedListItem>
                    ))}
                </GroupedList>
            )}

            {round.evaluation_status === 'failed' && isAnswer && (
                <div role="alert" className="flex gap-3">
                    <CircleAlert className="mt-0.5 shrink-0 text-danger" aria-hidden="true" />
                    <div className="flex min-w-0 flex-1 flex-col gap-1">
                        <p className="font-medium text-fg">A IA não avaliou os pedidos</p>
                        {round.evaluation_error && (
                            <p className="break-words whitespace-pre-wrap text-fg-muted">{round.evaluation_error}</p>
                        )}
                    </div>
                </div>
            )}

            {canEvaluate && (
                <div className="flex flex-wrap items-center gap-3">
                    <div className="w-36">
                        <BaseSelect
                            aria-label="Modelo da IA"
                            value={labelOf(model)}
                            onChange={(label) => {
                                const picked = models.find((candidate) => candidate.label === label);

                                if (picked) {
                                    setModel(picked.id);
                                }
                            }}
                            options={models.map((candidate) => candidate.label)}
                            placeholder="Escolha um modelo"
                            searchable={false}
                        />
                    </div>
                    <BaseButton
                        loading={isBusy}
                        title="Os pedidos que você já corrigiu à mão ficam como estão"
                        onClick={() => router.post(`/reviews/${reviewId}/evaluation`, { model }, visit)}
                    >
                        Avaliar de novo
                    </BaseButton>
                </div>
            )}
        </section>
    );
}

interface RequestProps {
    reviewId: number;
    request: AskedRequest;
    steps: Step[];
    isAnswer: boolean;
}

function Request({ reviewId, request, steps, isAnswer }: RequestProps) {
    const { step, evaluation } = request;
    const status =
        request.status === 'sent' && !isAnswer ? { ...statuses.sent, label: 'Enviado' } : statuses[request.status];
    const isOverruled =
        evaluation !== null && request.status !== (evaluation.addressed ? 'addressed' : 'not_addressed');
    const answers = steps.filter((candidate) => evaluation?.steps.includes(candidate.id));

    return (
        <>
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                <Pill tone={status.tone}>
                    <status.icon aria-hidden="true" />
                    {status.label}
                </Pill>
                <Link
                    href={`/reviews/${reviewId}/steps/${step.id}`}
                    title={`${step.file_path}: o passo em que você pediu`}
                    className="min-w-0 rounded-sm font-mono text-code break-all text-fg hover:underline"
                >
                    {step.symbol_name ?? step.file_path}
                </Link>
                <span className="text-sm text-fg-subtle">
                    {request.kind === 'change' ? 'Alteração' : 'Reversão'} pedida na rodada {request.round.number}
                </span>
            </div>
            {request.body && (
                <p
                    className="line-clamp-4 border-l-2 border-separator pl-3 break-words whitespace-pre-wrap text-fg-muted"
                    title={request.body}
                >
                    {request.body}
                </p>
            )}
            {evaluation && (
                <div>
                    {isOverruled && <p className="text-sm text-fg-muted">Você decidiu diferente da IA, que disse:</p>}
                    <Prose text={evaluation.note} />
                </div>
            )}
            {answers.length > 0 && (
                <p className="flex flex-wrap gap-x-3">
                    {answers.map((answer) => (
                        <Link
                            key={answer.id}
                            href={`/reviews/${reviewId}/steps/${answer.id}`}
                            title={answer.symbol_name ?? answer.file_path}
                            className="rounded-sm text-sm text-accent hover:underline"
                        >
                            Ver a alteração no passo {answer.position}
                        </Link>
                    ))}
                </p>
            )}
        </>
    );
}
