import { Link, router } from '@inertiajs/react';
import { CircleAlert, RotateCw, ScanSearch } from 'lucide-react';
import { useState } from 'react';

import BaseButton from '@/components/BaseButton';
import BaseSelect from '@/components/BaseSelect';
import Prose from '@/components/Prose';
import Working from '@/components/Working';
import { cx } from '@/classes';
import { useAiModel } from '@/hooks/useAiModel';
import { useArrival } from '@/hooks/useArrival';
import { plural } from '@/steps';
import type { Adherence, AdherenceNote, AgentModel, ReviewRound, Step } from '@/types/models';

interface Props {
    reviewId: number;
    round: ReviewRound;
    steps: Step[];
    adherence: Adherence | null;
    models: AgentModel[];
}

/** What was asked for and is missing, and what nobody asked for, as the AI sees it when the reviewer asks. */
export default function ReviewAdherence({ reviewId, round, steps, adherence, models }: Props) {
    const [model, setModel] = useAiModel(models);
    const [isRequesting, setRequesting] = useState(false);

    const status = round.adherence_status;

    // It starts by itself once the script is ready, so the wait for the script is already the wait for this...
    const isWaiting = status === 'generating';
    const isArriving = useArrival(isWaiting, round.id);

    const canRequest = round.status === 'in_review' && !isWaiting;
    const labelOf = (id: string) => models.find((candidate) => candidate.id === id)?.label ?? id;

    function request(): void {
        router.post(
            `/reviews/${reviewId}/adherence`,
            { model },
            {
                preserveScroll: true,
                preserveState: true,
                onStart: () => setRequesting(true),
                onFinish: () => setRequesting(false),
            },
        );
    }

    return (
        <div className={cx('flex flex-col gap-4 rounded-card bg-fill px-5 py-4', isArriving && 'sheen')}>
            <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3">
                <div className="flex min-w-0 flex-1 basis-64 flex-col gap-0.5">
                    <h3 className="font-medium text-fg">Aderência ao pedido</h3>
                    <div>
                        {isWaiting ? (
                            <div className="pt-4 pb-1">
                                <Working
                                    icon={ScanSearch}
                                    title="Comparando a mudança com o pedido"
                                    description="Procurando o que faltou e o que sobrou."
                                    outline={[
                                        ['w-full', 'w-11/12', 'w-3/5'],
                                        ['w-2/5', 'w-full', 'w-4/5'],
                                    ]}
                                />
                            </div>
                        ) : (
                            <p className="text-fg-muted" role="status">
                                {status === 'ready' && adherence
                                    ? `Analisada com ${labelOf(adherence.model)}.`
                                    : 'A IA compara a mudança com o que foi pedido: o que faltou e o que foi feito a mais.'}
                            </p>
                        )}
                    </div>
                </div>
                {canRequest && (
                    <div className="flex items-center gap-3">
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
                            icon={status === null ? <ScanSearch /> : <RotateCw />}
                            loading={isRequesting}
                            onClick={request}
                        >
                            {status === null ? 'Analisar' : status === 'failed' ? 'Tentar de novo' : 'Analisar de novo'}
                        </BaseButton>
                    </div>
                )}
            </div>

            {status === 'failed' && (
                <div role="alert" className="flex gap-3">
                    <CircleAlert className="mt-0.5 shrink-0 text-danger" aria-hidden="true" />
                    <div className="flex min-w-0 flex-1 flex-col gap-1">
                        <p className="font-medium text-fg">Não foi possível analisar a aderência</p>
                        {round.adherence_error && (
                            <p className="break-words whitespace-pre-wrap text-fg-muted">{round.adherence_error}</p>
                        )}
                    </div>
                </div>
            )}

            {status === 'ready' && adherence && (
                <div className={cx('flex flex-col gap-4', isArriving && 'arrive')}>
                    <Prose text={adherence.summary} />
                    <Notes
                        title="Pedido e não feito"
                        none="Nada do que foi pedido ficou de fora."
                        notes={adherence.not_done}
                        reviewId={reviewId}
                        steps={steps}
                    />
                    <Notes
                        title="Feito sem ser pedido"
                        none="Nada foi feito além do pedido."
                        notes={adherence.not_asked}
                        reviewId={reviewId}
                        steps={steps}
                    />
                    {adherence.unseen_steps > 0 && (
                        <p className="text-sm text-fg-subtle">
                            A mudança é grande: a IA não viu o código de{' '}
                            {plural(adherence.unseen_steps, 'passo', 'passos')}.
                        </p>
                    )}
                </div>
            )}
        </div>
    );
}

interface NotesProps {
    title: string;
    none: string;
    notes: AdherenceNote[];
    reviewId: number;
    steps: Step[];
}

function Notes({ title, none, notes, reviewId, steps }: NotesProps) {
    return (
        <div className="flex flex-col gap-2">
            <h4 className="font-medium text-fg">{title}</h4>
            {notes.length === 0 ? (
                <p className="text-fg-muted">{none}</p>
            ) : (
                <ul className="flex list-disc flex-col gap-2 pl-5 marker:text-fg-subtle">
                    {notes.map((note) => (
                        <li key={note.text}>
                            <Prose text={note.text} />
                            <span className="flex flex-wrap gap-x-3">
                                {steps
                                    .filter((step) => note.steps.includes(step.id))
                                    .map((step) => (
                                        <Link
                                            key={step.id}
                                            href={`/reviews/${reviewId}/steps/${step.id}`}
                                            title={step.symbol_name ?? step.file_path}
                                            className="rounded-sm text-sm text-accent hover:underline"
                                        >
                                            Passo {step.position}
                                        </Link>
                                    ))}
                            </span>
                        </li>
                    ))}
                </ul>
            )}
        </div>
    );
}
