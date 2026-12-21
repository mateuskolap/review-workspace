import { useEffect, useRef } from 'react';

import type { ExplanationStatus, RoundStatus } from '@/types/models';

/** Something that changed in a review, as the server pushes it. */
export type ReviewEvent =
    | { type: 'round'; round_id: number; status: RoundStatus }
    | { type: 'explanation'; step_id: number; status: ExplanationStatus | null }
    /** Events may have been missed, so the page should read its data again. */
    | { type: 'resync' };

/**
 * Listens to a review's live updates for as long as the page is open. Each time the connection opens, the first time
 * and after the browser reconnects on its own, `onEvent` gets a `resync`: whatever changed before that was not pushed.
 */
export function useReviewEvents(reviewId: number, onEvent: (event: ReviewEvent) => void): void {
    const handler = useRef(onEvent);

    useEffect(() => {
        handler.current = onEvent;
    });

    useEffect(() => {
        const source = new EventSource(`/reviews/${reviewId}/events`);

        source.addEventListener('open', () => handler.current({ type: 'resync' }));
        source.addEventListener('update', (message) => handler.current(JSON.parse(message.data) as ReviewEvent));

        return () => source.close();
    }, [reviewId]);
}
