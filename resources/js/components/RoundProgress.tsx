import ProgressBar from '@/components/ProgressBar';
import Spinner from '@/components/Spinner';
import type { HistoryRound } from '@/types/models';

/** Where a review's latest round is: its share of decided steps, or why it has none to decide yet. */
export default function RoundProgress({ round }: { round: HistoryRound }) {
    if (round.status === 'analyzing') {
        return (
            <span className="flex items-center gap-2 text-fg-muted">
                <Spinner className="text-accent" />
                <span className="shimmer">Analisando…</span>
            </span>
        );
    }

    if (round.status === 'failed') {
        return <span className="text-danger">A análise falhou</span>;
    }

    if (round.status === 'batch_sent') {
        return <span className="text-accent">Lote enviado</span>;
    }

    if (round.status === 'closed') {
        return <span className="text-fg-muted">Rodada fechada</span>;
    }

    const steps = Object.values(round.decisions).reduce((sum, count) => sum + count, 0);
    const decided = steps - (round.decisions.pending ?? 0);

    if (steps === 0) {
        return null;
    }

    return (
        <>
            <ProgressBar label="Progresso da rodada" value={decided} total={steps} className="min-w-0 flex-1" />
            <span className="min-w-20 shrink-0 text-right text-fg-muted tabular-nums" title="Passos decididos">
                {decided} de {steps}
            </span>
        </>
    );
}
