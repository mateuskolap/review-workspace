import type { Review, RoundStatus } from '@/types/models';

/** What the review is called: its two branches, or the name given to its patch. */
export function reviewTitle({ source }: Review): string {
    return 'name' in source ? source.name : `${source.head} → ${source.base}`;
}

/** Whether nothing but a patch is known of the change: no commit, no branch, and no code around it. */
export function isPatchOnly(review: Review): boolean {
    return review.source_type === 'patch';
}

export const roundStatuses: Record<RoundStatus, string> = {
    analyzing: 'Analisando',
    in_review: 'Em revisão',
    batch_sent: 'Lote enviado',
    closed: 'Fechada',
    failed: 'A análise falhou',
};
