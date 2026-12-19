import { useSyncExternalStore } from 'react';

const storageKey = 'sidebar';

let isOpen: boolean | null = null;
const listeners = new Set<() => void>();

/**
 * Whether the sidebar is open, saved in the browser. The layout's styles read the
 * data-sidebar attribute on <html>, which resources/views/app.html sets before the
 * first paint, so a closed sidebar never flashes open on reload.
 */
export function useSidebar() {
    const open = useSyncExternalStore(subscribe, load, () => true);

    return { isOpen: open, toggle };
}

function toggle(): void {
    isOpen = !load();

    const state = isOpen ? 'open' : 'closed';

    document.documentElement.dataset.sidebar = state;
    localStorage.setItem(storageKey, state);
    listeners.forEach((listener) => listener());
}

function subscribe(listener: () => void): () => void {
    listeners.add(listener);

    return () => listeners.delete(listener);
}

function load(): boolean {
    isOpen ??= localStorage.getItem(storageKey) !== 'closed';

    return isOpen;
}
