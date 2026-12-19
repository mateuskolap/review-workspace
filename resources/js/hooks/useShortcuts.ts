import { useEffect, useLayoutEffect, useRef, useSyncExternalStore } from 'react';

export interface Shortcut {
    /** The `KeyboardEvent.key` value that triggers the shortcut, such as `j` or `?`. */
    key: string;
    /** Requires Ctrl, or ⌘ on macOS. Such shortcuts also work while typing, since they never type a character. */
    mod?: boolean;
    /** Portuguese description shown in the shortcuts dialog. */
    description: string;
    handler: (event: KeyboardEvent) => void;
}

interface Registration {
    shortcuts: Shortcut[];
}

let registrations: Registration[] = [];
let registered: Shortcut[] = [];
let isListening = false;
const listeners = new Set<() => void>();

/**
 * Registers shortcuts for the lifetime of the calling component, so each
 * page declares its own and they disappear when the page is left.
 */
export function useShortcuts(shortcuts: Shortcut[]): void {
    const registration = useRef<Registration>({ shortcuts });

    // Handlers close over the latest render, so a key always acts on the props the page shows now...
    useLayoutEffect(() => {
        registration.current.shortcuts = shortcuts;
    });

    useEffect(() => {
        const current = registration.current;

        listen();
        registrations = [...registrations, current];
        emit();

        return () => {
            registrations = registrations.filter((candidate) => candidate !== current);
            emit();
        };
    }, []);
}

/** Every shortcut registered right now, for the shortcuts dialog. */
export function useRegisteredShortcuts(): Shortcut[] {
    return useSyncExternalStore(
        subscribe,
        () => registered,
        () => registered,
    );
}

/** The keys to show for a shortcut, such as `['Ctrl', 'K']` or `['?']`. */
export function shortcutKeys(shortcut: Pick<Shortcut, 'key' | 'mod'>, mac = isMac()): string[] {
    if (!shortcut.mod) {
        return [shortcut.key];
    }

    return [mac ? '⌘' : 'Ctrl', shortcut.key.toUpperCase()];
}

/** Like shortcutKeys, settled after hydration: the server renders Ctrl, since it can't tell ⌘ from Ctrl. */
export function useShortcutKeys(shortcut: Pick<Shortcut, 'key' | 'mod'>): string[] {
    const mac = useSyncExternalStore(
        () => () => undefined,
        isMac,
        () => false,
    );

    return shortcutKeys(shortcut, mac);
}

/** Whether the event carries the platform's command modifier: ⌘ on macOS, Ctrl elsewhere. */
export function hasModifier(event: KeyboardEvent | { metaKey: boolean; ctrlKey: boolean }): boolean {
    return isMac() ? event.metaKey : event.ctrlKey;
}

function subscribe(listener: () => void): () => void {
    listeners.add(listener);

    return () => listeners.delete(listener);
}

function emit(): void {
    registered = registrations.flatMap((registration) => registration.shortcuts);
    listeners.forEach((listener) => listener());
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
    if (
        (!mod && isTypingTarget(event.target)) ||
        document.querySelector('dialog:modal, [role="dialog"][aria-modal="true"]')
    ) {
        return;
    }

    const key = mod ? event.key.toLowerCase() : event.key;
    const shortcut = registrations
        .flatMap((registration) => registration.shortcuts)
        .findLast((candidate) => candidate.key === key && !!candidate.mod === mod);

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
