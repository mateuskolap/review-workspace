import { onBeforeUnmount, onMounted, watch } from 'vue';

const maxSecondsPerReport = 3600;
const reportEveryMs = 30_000;

/**
 * Counts the time the reviewer spends on whatever `target` points to, only while the tab is visible, and reports it
 * to the URL `target` gives. A null target stops the counting. The time goes out when the target changes, the tab is
 * hidden or closed, and every half minute, so little is lost if the browser dies.
 */
export function useTimeSpent(target: () => string | null): void {
    let current: string | null = null;
    let startedAt: number | null = null;
    let accumulatedMs = 0;
    let timer: number | undefined;

    function pause(): void {
        if (startedAt !== null) {
            accumulatedMs += performance.now() - startedAt;
            startedAt = null;
        }
    }

    function resume(): void {
        if (startedAt === null && current !== null && document.visibilityState === 'visible') {
            startedAt = performance.now();
        }
    }

    /** Reports the whole seconds counted so far and keeps the remainder for the next report. */
    function report(): void {
        pause();

        const seconds = Math.min(Math.floor(accumulatedMs / 1000), maxSecondsPerReport);

        if (current !== null && seconds >= 1) {
            accumulatedMs -= seconds * 1000;
            send(current, seconds);
        }

        resume();
    }

    function follow(next: string | null): void {
        report();
        pause();
        accumulatedMs = 0;
        current = next;
        resume();
    }

    function onVisibilityChange(): void {
        if (document.visibilityState === 'hidden') {
            report();
            pause();
        } else {
            resume();
        }
    }

    onMounted(() => {
        document.addEventListener('visibilitychange', onVisibilityChange);
        window.addEventListener('pagehide', report);
        timer = window.setInterval(report, reportEveryMs);
        follow(target());
    });

    watch(target, follow);

    onBeforeUnmount(() => {
        document.removeEventListener('visibilitychange', onVisibilityChange);
        window.removeEventListener('pagehide', report);
        window.clearInterval(timer);
        follow(null);
    });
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
