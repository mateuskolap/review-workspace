import { onMounted, readonly, ref } from 'vue';

const storageKey = 'sidebar';

const isOpen = ref(true);
let isLoaded = false;

/**
 * Whether the sidebar is open, saved in the browser. The layout's styles read the
 * data-sidebar attribute on <html>, which resources/views/app.html sets before the
 * first paint, so a closed sidebar never flashes open on reload.
 */
export function useSidebar() {
    onMounted(load);

    return {
        isOpen: readonly(isOpen),
        toggle: () => {
            isOpen.value = !isOpen.value;
            apply();
        },
    };
}

function load(): void {
    if (isLoaded) {
        return;
    }

    isOpen.value = localStorage.getItem(storageKey) !== 'closed';
    isLoaded = true;
}

function apply(): void {
    const state = isOpen.value ? 'open' : 'closed';

    document.documentElement.dataset.sidebar = state;
    localStorage.setItem(storageKey, state);
}
