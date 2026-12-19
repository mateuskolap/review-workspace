import { onMounted, readonly, ref } from 'vue';

export type Theme = 'system' | 'light' | 'dark';
export type UiFont = 'inter' | 'geist' | 'system';
export type CodeFont = 'jetbrains-mono' | 'geist-mono' | 'system';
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
    { value: 'geist-mono', label: 'Geist Mono', note: 'Esta fonte não tem ligaduras.' },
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

const appearance = ref<Appearance>({ ...defaults });
let isLoaded = false;

/**
 * The panel's look, saved in the browser. resources/views/app.html applies the saved
 * values before the first paint; this composable reads and changes them afterwards.
 */
export function useAppearance() {
    // Read after mounting, so the server render and the hydration agree on the defaults...
    onMounted(load);

    return {
        appearance: readonly(appearance),
        update: (changes: Partial<Appearance>) => {
            appearance.value = { ...appearance.value, ...changes };
            apply();
        },
    };
}

function load(): void {
    if (isLoaded) {
        return;
    }

    try {
        const saved: unknown = JSON.parse(localStorage.getItem(storageKey) ?? 'null');

        appearance.value = { ...defaults, ...pickKnown(saved) };
    } catch {
        localStorage.removeItem(storageKey);
    }

    isLoaded = true;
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

function apply(): void {
    Object.assign(document.documentElement.dataset, appearance.value);
    localStorage.setItem(storageKey, JSON.stringify(appearance.value));
}
