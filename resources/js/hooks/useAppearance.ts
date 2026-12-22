import { useSyncExternalStore } from 'react';

export type Theme = 'system' | 'light' | 'dark';
export type UiFont = 'inter' | 'geist' | 'system';
export type CodeFont = 'jetbrains-mono' | 'fira-code' | 'system';
export type CodeSize = '12' | '13' | '14' | '15' | '16';

export interface Appearance {
    theme: Theme;
    fontUi: UiFont;
    fontCode: CodeFont;
    codeSize: CodeSize;
    ligatures: 'on' | 'off';
}

export const themes: { value: Theme; label: string }[] = [
    { value: 'system', label: 'Sistema' },
    { value: 'light', label: 'Claro' },
    { value: 'dark', label: 'Escuro' },
];

export const uiFonts: { value: UiFont; label: string }[] = [
    { value: 'inter', label: 'Inter' },
    { value: 'geist', label: 'Geist' },
    { value: 'system', label: 'Fonte do sistema' },
];

export const codeFonts: { value: CodeFont; label: string; note?: string }[] = [
    { value: 'jetbrains-mono', label: 'JetBrains Mono' },
    { value: 'fira-code', label: 'Fira Code' },
    { value: 'system', label: 'Fonte do sistema', note: 'As ligaduras dependem da fonte instalada.' },
];

export const codeSizes: { value: CodeSize; label: string }[] = (['12', '13', '14', '15', '16'] as const).map(
    (size) => ({ value: size, label: `${size} px` }),
);

const storageKey = 'appearance';

const defaults: Appearance = {
    theme: 'system',
    fontUi: 'inter',
    fontCode: 'jetbrains-mono',
    codeSize: '14',
    ligatures: 'on',
};

let appearance: Appearance | null = null;
const listeners = new Set<() => void>();
const themeListeners = new Set<() => void>();

/**
 * The panel's look, saved in the browser. resources/views/app.html applies the saved
 * values before the first paint; this hook reads and changes them afterwards.
 */
export function useAppearance() {
    // The server snapshot keeps the defaults, so the server render and the hydration agree...
    const current = useSyncExternalStore(subscribe, load, () => defaults);

    return { appearance: current, update };
}

/** The theme in use, with "system" already resolved. */
export function useTheme(): 'light' | 'dark' {
    return useSyncExternalStore(subscribeToTheme, currentTheme, () => 'light' as const);
}

function update(changes: Partial<Appearance>): void {
    appearance = { ...load(), ...changes };

    const { theme, ...rest } = appearance;

    Object.assign(document.documentElement.dataset, rest);
    applyTheme(theme);
    localStorage.setItem(storageKey, JSON.stringify(appearance));
    listeners.forEach((listener) => listener());
}

/** data-theme holds the theme in use, never "system": the glass components read it as light or dark. */
function applyTheme(theme: Theme): void {
    const resolved = theme === 'system' ? (systemScheme.matches ? 'dark' : 'light') : theme;

    document.documentElement.dataset.theme = resolved;
    themeListeners.forEach((listener) => listener());
}

function currentTheme(): 'light' | 'dark' {
    return document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light';
}

function subscribeToTheme(listener: () => void): () => void {
    themeListeners.add(listener);

    return () => themeListeners.delete(listener);
}

let systemScheme: MediaQueryList;

function subscribe(listener: () => void): () => void {
    if (!systemScheme) {
        systemScheme = matchMedia('(prefers-color-scheme: dark)');
        systemScheme.addEventListener('change', () => applyTheme(load().theme));
    }

    listeners.add(listener);

    return () => listeners.delete(listener);
}

function load(): Appearance {
    if (appearance) {
        return appearance;
    }

    try {
        const saved: unknown = JSON.parse(localStorage.getItem(storageKey) ?? 'null');

        appearance = { ...defaults, ...pickKnown(saved) };
    } catch {
        localStorage.removeItem(storageKey);
        appearance = defaults;
    }

    return appearance;
}

function pickKnown(saved: unknown): Partial<Appearance> {
    if (typeof saved !== 'object' || saved === null) {
        return {};
    }

    const allowed: Record<string, string[]> = {
        theme: themes.map(({ value }) => value),
        fontUi: uiFonts.map(({ value }) => value),
        fontCode: codeFonts.map(({ value }) => value),
        codeSize: codeSizes.map(({ value }) => value),
        ligatures: ['on', 'off'],
    };

    return Object.fromEntries(
        Object.entries(saved).filter(([key, value]) => allowed[key]?.includes(value)),
    ) as Partial<Appearance>;
}
