import { useLayoutEffect, useSyncExternalStore } from 'react';

const storageKey = 'sidebar';

/** The page where a step is reviewed. Its three columns need the room, so it opens with the sidebar closed. */
const reviewPage = 'Steps/Show';

/** What the reviewer chose for the other pages. */
let saved: boolean | null = null;
/** Whether it is open on the review page, only for this stay there; none on the other pages. */
let duringReview: boolean | null = null;
const listeners = new Set<() => void>();

/**
 * Whether the sidebar is open, saved in the browser. On the review page it starts closed, and opening it there lasts
 * from step to step, until the reviewer leaves, without changing what is saved. The layout's styles read the
 * data-sidebar attribute on <html>, which resources/views/app.html sets before the first paint, so a closed sidebar
 * never flashes open on reload.
 */
export function useSidebar(page: string) {
    const open = useSyncExternalStore(subscribe, load, () => true);
    const isReviewing = page === reviewPage;

    useLayoutEffect(() => {
        duringReview = isReviewing ? false : null;
        apply();
    }, [isReviewing]);

    return { isOpen: open, toggle };
}

function toggle(): void {
    const next = !load();

    if (duringReview === null) {
        saved = next;
        localStorage.setItem(storageKey, next ? 'open' : 'closed');
    } else {
        duringReview = next;
    }

    apply();
    slide(next ? 'opening' : 'closing');
}

let sliding = 0;

/** Slides the content to its new place, only when the reviewer asked for it (see sidebar-slide in app.css). */
function slide(direction: 'opening' | 'closing'): void {
    const { dataset } = document.documentElement;

    clearTimeout(sliding);
    dataset.sidebarMoving = direction;
    sliding = window.setTimeout(() => delete dataset.sidebarMoving, 200);
}

function apply(): void {
    document.documentElement.dataset.sidebar = load() ? 'open' : 'closed';
    listeners.forEach((listener) => listener());
}

function subscribe(listener: () => void): () => void {
    listeners.add(listener);

    return () => listeners.delete(listener);
}

function load(): boolean {
    saved ??= localStorage.getItem(storageKey) !== 'closed';

    return duringReview ?? saved;
}
