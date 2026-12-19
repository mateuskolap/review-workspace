import { onBeforeUnmount, onMounted, readonly, ref, shallowRef } from 'vue';

export interface Shortcut {
    /** The `KeyboardEvent.key` value that triggers the shortcut, such as `j` or `?`. */
    key: string;
    /** Requires Ctrl, or ⌘ on macOS. Such shortcuts also work while typing, since they never type a character. */
    mod?: boolean;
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

/** The keys to show for a shortcut, such as `['Ctrl', 'K']` or `['?']`. */
export function shortcutKeys(shortcut: Pick<Shortcut, 'key' | 'mod'>): string[] {
    if (!shortcut.mod) {
        return [shortcut.key];
    }

    return [isMac() ? '⌘' : 'Ctrl', shortcut.key.toUpperCase()];
}

/** Like shortcutKeys, settled after mounting: the server renders Ctrl, since it can't tell ⌘ from Ctrl. */
export function useShortcutKeys(shortcut: Pick<Shortcut, 'key' | 'mod'>) {
    const keys = ref(shortcut.mod ? ['Ctrl', shortcut.key.toUpperCase()] : [shortcut.key]);

    onMounted(() => (keys.value = shortcutKeys(shortcut)));

    return readonly(keys);
}

/** Whether the event carries the platform's command modifier: ⌘ on macOS, Ctrl elsewhere. */
export function hasModifier(event: KeyboardEvent): boolean {
    return isMac() ? event.metaKey : event.ctrlKey;
}

function listen(): void {
    if (isListening) {
        return;
    }

    document.addEventListener('keydown', dispatch);
    isListening = true;
}

function dispatch(event: KeyboardEvent): void {
    if (event.defaultPrevented || event.isComposing || event.altKey) {
        return;
    }

    const mod = hasModifier(event);

    if (!mod && (event.ctrlKey || event.metaKey)) {
        return;
    }

    // An open modal owns the keyboard: it handles its own keys, and page shortcuts wait until it closes...
    if ((!mod && isTypingTarget(event.target)) || document.querySelector('dialog:modal')) {
        return;
    }

    const key = mod ? event.key.toLowerCase() : event.key;
    const shortcut = registered.value.findLast((candidate) => candidate.key === key && !!candidate.mod === mod);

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

function isMac(): boolean {
    return typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.userAgent);
}
