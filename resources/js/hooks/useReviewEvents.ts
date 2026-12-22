import { useEffect, useRef } from 'react';

import type {
    AdherenceStatus,
    Delivery,
    EvaluationStatus,
    ExplanationStatus,
    Message,
    ReviewRound,
    RoundStatus,
} from '@/types/models';

/** Something that changed in a review, as the server pushes it. */
export type ReviewEvent =
    | { type: 'round'; round_id: number; status: RoundStatus }
    | { type: 'adherence'; round_id: number; status: AdherenceStatus | null }
    | { type: 'evaluation'; round_id: number; status: EvaluationStatus | null }
    /** The AI is naming the parts of a round, or ended. */
    | { type: 'titles'; round_id: number; status: ReviewRound['titles_status'] }
    | { type: 'explanation'; step_id: number; status: ExplanationStatus | null }
    /** A message arrived in the chat of a step, or of the whole review (no step), or an answer grew or ended. */
    | { type: 'message'; step_id: number | null; message: Message }
    /** Something went to the agent's session, or its work on it moved on or ended. */
    | { type: 'delivery'; delivery: Delivery }
    /** Events may have been missed, so the page should read its data again. */
    | { type: 'resync' };

/**
 * Listens to a review's live updates while the page is visible. Each time the connection opens, the first time, after
 * the browser reconnects on its own, and when the tab comes back to the front, `onEvent` gets a `resync`: whatever
 * changed before that was not pushed.
 *
 * A hidden tab lets go of its stream because the browser keeps at most six connections per host over HTTP/1.1, and a
 * few tabs of the panel holding one each would leave every other request of the panel waiting in line.
 */
export function useReviewEvents(reviewId: number, onEvent: (event: ReviewEvent) => void): void {
    const handler = useRef(onEvent);

    useEffect(() => {
        handler.current = onEvent;
    });

    useEffect(() => {
        let source: EventSource | null = null;

        function connect(): void {
            source = new EventSource(`/reviews/${reviewId}/events`);
            source.addEventListener('open', () => handler.current({ type: 'resync' }));
            source.addEventListener('update', (message) => handler.current(JSON.parse(message.data) as ReviewEvent));
        }

        function disconnect(): void {
            source?.close();
            source = null;
        }

        function follow(): void {
            if (document.visibilityState === 'visible') {
                if (!source) {
                    connect();
                }
            } else {
                disconnect();
            }
        }

        follow();
        document.addEventListener('visibilitychange', follow);

        return () => {
            document.removeEventListener('visibilitychange', follow);
            disconnect();
        };
    }, [reviewId]);
}
