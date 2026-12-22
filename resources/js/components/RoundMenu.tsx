import { router } from '@inertiajs/react';
import { Layers } from 'lucide-react';

import { cx } from '@/classes';
import BaseMenu, { BaseMenuItem } from '@/components/BaseMenu';
import type { ReviewRound, RoundStatus, RoundSummary } from '@/types/models';

const statuses: Record<RoundStatus, string> = {
    analyzing: 'Analisando',
    in_review: 'Em revisão',
    batch_sent: 'Lote enviado',
    closed: 'Fechada',
    failed: 'A análise falhou',
};

interface Props {
    reviewId: number;
    /** The round on the page. */
    round: ReviewRound;
    rounds: RoundSummary[];
}

/** Which round the page is about, and, once there are others, a menu to go to them. */
export default function RoundMenu({ reviewId, round, rounds }: Props) {
    if (rounds.length < 2) {
        return (
            <span className="flex shrink-0 items-center gap-2 text-fg-muted">
                <Layers className="text-fg-subtle" aria-hidden="true" />
                Rodada {round.number}
            </span>
        );
    }

    // The capsule keeps to the top of what holds it, so it gets a box of its own to be centered in a header...
    return (
        <span className="flex shrink-0">
            <BaseMenu
                icon={Layers}
                label={`Rodada ${round.number} de ${rounds.length}`}
                title="Ver outra rodada"
                menuLabel="Rodadas da revisão"
            >
                {rounds.map((candidate) => (
                    <BaseMenuItem
                        key={candidate.id}
                        aria-current={candidate.id === round.id ? 'page' : undefined}
                        onSelect={() => router.visit(`/reviews/${reviewId}?round=${candidate.number}`)}
                    >
                        <span className={cx(candidate.id === round.id && 'font-semibold')}>
                            Rodada {candidate.number}
                        </span>
                        <span className="ml-auto pl-6 text-sm text-fg-muted">{statuses[candidate.status]}</span>
                    </BaseMenuItem>
                ))}
            </BaseMenu>
        </span>
    );
}
