import { useEffect, useRef } from 'react';

const maxSecondsPerReport = 3600;
const reportEveryMs = 30_000;

interface Clock {
    target: string | null;
    startedAt: number | null;
    accumulatedMs: number;
}

/**
 * Counts the time the reviewer spends on `target`, only while the tab is visible, and reports it to that URL. A null
 * target stops the counting. The time goes out when the target changes, the tab is hidden or closed, and every half
 * minute, so little is lost if the browser dies.
 */
export function useTimeSpent(target: string | null): void {
    const clock = useRef<Clock>({ target: null, startedAt: null, accumulatedMs: 0 });

    useEffect(() => {
        const state = clock.current;
        const onVisibilityChange = () => (document.visibilityState === 'hidden' ? report(state) : resume(state));
        const onPageHide = () => report(state);
        const timer = window.setInterval(onPageHide, reportEveryMs);

        document.addEventListener('visibilitychange', onVisibilityChange);
        window.addEventListener('pagehide', onPageHide);

        return () => {
            document.removeEventListener('visibilitychange', onVisibilityChange);
            window.removeEventListener('pagehide', onPageHide);
            window.clearInterval(timer);
            follow(state, null);
        };
    }, []);

    useEffect(() => follow(clock.current, target), [target]);
}

function pause(clock: Clock): void {
    if (clock.startedAt !== null) {
        clock.accumulatedMs += performance.now() - clock.startedAt;
        clock.startedAt = null;
    }
}

function resume(clock: Clock): void {
    if (clock.startedAt === null && clock.target !== null && document.visibilityState === 'visible') {
        clock.startedAt = performance.now();
    }
}

/** Reports the whole seconds counted so far and keeps the remainder for the next report. */
function report(clock: Clock): void {
    pause(clock);

    const seconds = Math.min(Math.floor(clock.accumulatedMs / 1000), maxSecondsPerReport);

    if (clock.target !== null && seconds >= 1) {
        clock.accumulatedMs -= seconds * 1000;
        send(clock.target, seconds);
    }

    resume(clock);
}

function follow(clock: Clock, next: string | null): void {
    if (clock.target === next) {
        return;
    }

    report(clock);
    pause(clock);
    clock.accumulatedMs = 0;
    clock.target = next;
    resume(clock);
}

/** A plain request instead of an Inertia visit: reporting must never replace the page or cancel a visit. */
function send(url: string, seconds: number): void {
    const token = decodeURIComponent(document.cookie.match(/(?:^|; )XSRF-TOKEN=([^;]*)/)?.[1] ?? '');

    fetch(url, {
        method: 'PUT',
        keepalive: true,
        headers: {
            'Content-Type': 'application/json',
            Accept: 'application/json',
            'X-Requested-With': 'XMLHttpRequest',
            'X-XSRF-TOKEN': token,
        },
        body: JSON.stringify({ seconds }),
    }).catch(() => undefined);
}
