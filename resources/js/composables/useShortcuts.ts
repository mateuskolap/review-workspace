import { onBeforeUnmount, onMounted, readonly, ref, shallowRef } from 'vue';

export interface Shortcut {
    /** The `KeyboardEvent.key` value that triggers the shortcut, such as `j` or `?`. */
    key: string;
    /** Portuguese description shown in the shortcuts dialog. */
    description: string;
    handler: (event: KeyboardEvent) => void;
}

const registered = shallowRef<Shortcut[]>([]);
const isHelpOpen = ref(false);
let isListening = false;

/**
 * Registers shortcuts for the lifetime of the calling component, so each
 * page declares its own and they disappear when the page is left.
 */
export function useShortcuts(shortcuts: Shortcut[]): void {
    onMounted(() => {
        listen();
        registered.value = [...registered.value, ...shortcuts];
    });

    onBeforeUnmount(() => {
        registered.value = registered.value.filter((shortcut) => !shortcuts.includes(shortcut));
    });
}

export function useShortcutsHelp() {
    return {
        shortcuts: readonly(registered),
        isOpen: isHelpOpen,
        toggle: () => (isHelpOpen.value = !isHelpOpen.value),
    };
}

function listen(): void {
    if (isListening) {
        return;
    }

    document.addEventListener('keydown', dispatch);
    isListening = true;
}

function dispatch(event: KeyboardEvent): void {
    if (event.defaultPrevented || event.isComposing || event.ctrlKey || event.metaKey || event.altKey) {
        return;
    }

    // An open modal owns the keyboard: it handles its own keys, and page shortcuts wait until it closes...
    if (isTypingTarget(event.target) || document.querySelector('dialog:modal')) {
        return;
    }

    const shortcut = registered.value.findLast((candidate) => candidate.key === event.key);

    if (!shortcut) {
        return;
    }

    event.preventDefault();
    shortcut.handler(event);
}

function isTypingTarget(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLElement)) {
        return false;
    }

    if (target.isContentEditable) {
        return true;
    }

    if (target instanceof HTMLInputElement) {
        return !['button', 'checkbox', 'radio', 'reset', 'submit', 'range', 'color', 'file'].includes(target.type);
    }

    return target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement;
}
