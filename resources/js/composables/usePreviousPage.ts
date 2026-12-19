import { router } from '@inertiajs/vue3';
import { shallowRef } from 'vue';

const previous = shallowRef<string | null>(null);
let current: string | null = null;
let isTracking = false;

function pathOf(url: string): string {
    const parsed = new URL(url, window.location.origin);

    return `${parsed.pathname}${parsed.search}`;
}

/** The page the visitor came from, if it is one of ours and not the page they are on. */
function sameOriginReferrer(): string | null {
    if (!document.referrer) {
        return null;
    }

    const referrer = new URL(document.referrer);

    return referrer.origin === window.location.origin && referrer.pathname !== window.location.pathname
        ? pathOf(document.referrer)
        : null;
}

/** Starts remembering the page before the current one. Call once, when the app boots. */
export function trackPreviousPage(): void {
    if (isTracking || typeof window === 'undefined') {
        return;
    }

    isTracking = true;
    current = pathOf(window.location.href);
    previous.value = sameOriginReferrer();

    router.on('navigate', (event) => {
        const next = pathOf(event.detail.page.url);

        // A reload, a partial visit or a redirect back to the same page keeps the page we came from...
        if (
            current &&
            new URL(next, window.location.origin).pathname !== new URL(current, window.location.origin).pathname
        ) {
            previous.value = current;
        }

        current = next;
    });
}

/** The path of the page the visitor was on before this one, for a "back" that follows where they came from. */
export function usePreviousPage(fallback: string) {
    return {
        previous,
        /** The page before this one, or `fallback` when there is none. */
        path: () => previous.value ?? fallback,
    };
}
