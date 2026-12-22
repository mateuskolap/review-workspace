import { router } from '@inertiajs/react';
import { CircleAlert, ListTree, RotateCw, Split } from 'lucide-react';
import { useState } from 'react';

import BaseButton from '@/components/BaseButton';
import { toast } from '@/components/liquid-glass/glass-toast';
import { formatMinutes } from '@/format';
import { filesOf, minutesOf } from '@/parts';
import { isCollapsed, plural } from '@/steps';
import type { Review, ReviewRound, Step } from '@/types/models';

interface Props {
    review: Review;
    round: ReviewRound;
    steps: Step[];
    /** The parts the panel offers, as the ids of their steps; null when it doesn't. */
    proposal: number[][] | null;
}

/** Whether a large round is reviewed in parts: the offer, and the way back from either answer. */
export default function ReviewSplit({ review, round, steps, proposal }: Props) {
    const [choice, setChoice] = useState<'divided' | 'whole' | null>(null);
    const [isRequesting, setRequesting] = useState(false);

    function choose(divided: boolean): void {
        router.put(
            `/reviews/${review.id}/split`,
            { divided },
            {
                preserveScroll: true,
                onStart: () => setChoice(divided ? 'divided' : 'whole'),
                onError: () => toast.error('Não foi possível mudar o roteiro.'),
                onFinish: () => setChoice(null),
            },
        );
    }

    function requestTitles(): void {
        router.post(
            `/reviews/${review.id}/part-titles`,
            {},
            {
                preserveScroll: true,
                onStart: () => setRequesting(true),
                onError: () => toast.error('Não foi possível pedir os títulos.'),
                onFinish: () => setRequesting(false),
            },
        );
    }

    if (round.status !== 'in_review') {
        return null;
    }

    if (round.split === 'accepted') {
        return (
            <div className="flex flex-col gap-3">
                {round.titles_status === 'failed' && (
                    <div role="alert" className="flex flex-wrap items-center gap-3 rounded-card bg-fill px-5 py-4">
                        <CircleAlert className="shrink-0 self-start text-danger" aria-hidden="true" />
                        <div className="flex min-w-0 flex-1 basis-64 flex-col gap-1">
                            <p className="font-medium text-fg">A IA não deu títulos às partes</p>
                            {round.titles_error && (
                                <p className="break-words whitespace-pre-wrap text-fg-muted">{round.titles_error}</p>
                            )}
                        </div>
                        <BaseButton icon={<RotateCw />} loading={isRequesting} onClick={requestTitles}>
                            Tentar de novo
                        </BaseButton>
                    </div>
                )}
                <BaseButton
                    variant="ghost"
                    size="sm"
                    className="self-start"
                    icon={<ListTree />}
                    loading={choice === 'whole'}
                    title="Desfaz as partes e volta à ordem de antes; as decisões ficam"
                    onClick={() => choose(false)}
                >
                    Voltar ao roteiro único
                </BaseButton>
            </div>
        );
    }

    if (!proposal) {
        return null;
    }

    if (round.split === 'declined') {
        return (
            <BaseButton
                variant="ghost"
                size="sm"
                className="self-start"
                icon={<Split />}
                loading={choice === 'divided'}
                title={`Dividir o roteiro em ${proposal.length} partes; as decisões ficam`}
                onClick={() => choose(true)}
            >
                Dividir em partes
            </BaseButton>
        );
    }

    const byId = new Map(steps.map((step) => [step.id, step]));
    const parts = proposal.map((ids) => ids.map((id) => byId.get(id)).filter((step) => step !== undefined));
    const limits = review.repository?.settings;

    return (
        <section aria-labelledby="split-title" className="flex flex-col gap-4 rounded-card bg-fill px-5 py-4">
            <div className="flex gap-3">
                <Split className="mt-0.5 shrink-0 text-accent" aria-hidden="true" />
                <div className="flex min-w-0 flex-1 flex-col gap-1">
                    <h3 id="split-title" className="font-medium text-fg">
                        Esta mudança é grande. Quer revisá-la em {parts.length} partes?
                    </h3>
                    <p className="text-fg-muted">
                        {limits &&
                            `Ela passa do limite deste repositório, de ${plural(limits.max_steps, 'passo', 'passos')} ou ${formatMinutes(limits.max_minutes)}. `}
                        Cada parte só depende dela mesma e das anteriores. O lote continua sendo um só, no fim da
                        rodada.
                    </p>
                </div>
            </div>

            <ol className="flex flex-col gap-2 pl-7">
                {parts.map((members, index) => {
                    const minutes = minutesOf(members);
                    const count = members.filter((step) => !isCollapsed(step)).length;

                    return (
                        <li key={proposal[index][0]} className="flex items-baseline gap-3">
                            <span className="min-w-14 shrink-0 text-fg-muted tabular-nums">Parte {index + 1}</span>
                            <span className="min-w-0 flex-1 font-mono text-code break-words text-fg">
                                {filesOf(members)}
                            </span>
                            <span className="shrink-0 text-right text-fg-muted tabular-nums">
                                {plural(count, 'passo', 'passos')}
                                {minutes !== null && ` · ${formatMinutes(minutes)}`}
                            </span>
                        </li>
                    );
                })}
            </ol>

            <div className="flex flex-wrap justify-end gap-3">
                <BaseButton loading={choice === 'whole'} disabled={choice !== null} onClick={() => choose(false)}>
                    Seguir com o roteiro único
                </BaseButton>
                <BaseButton
                    variant="primary"
                    loading={choice === 'divided'}
                    disabled={choice !== null}
                    onClick={() => choose(true)}
                >
                    Dividir em {parts.length} partes
                </BaseButton>
            </div>
        </section>
    );
}
