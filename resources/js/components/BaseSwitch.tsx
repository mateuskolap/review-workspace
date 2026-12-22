import { useSyncExternalStore } from 'react';

import { Switch } from '@/components/liquid-glass/controls/Switch';

interface Props {
    checked: boolean;
    onChange: (checked: boolean) => void;
    label: string;
    description?: string;
}

// The accent of each theme (--accent in app.css) in hex, the only notation the kit's canvas takes.
const tracks = { light: '#3463a6', dark: '#83adea' };

/** An on/off setting that takes effect at once. */
export default function BaseSwitch({ checked, onChange, label, description }: Props) {
    const theme = useSyncExternalStore(watchTheme, currentTheme, () => 'light' as const);

    return (
        // The switch is the label's control, so its text names it and toggles it.
        <label className="flex cursor-pointer items-center justify-between gap-6 select-none">
            <span className="flex flex-col gap-0.5">
                <span className="text-sm font-medium text-fg">{label}</span>
                {description && <span className="text-sm text-fg-muted">{description}</span>}
            </span>
            <Switch checked={checked} onChange={onChange} label="" color={tracks[theme]} />
        </label>
    );
}

function currentTheme(): 'light' | 'dark' {
    return document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light';
}

function watchTheme(listener: () => void): () => void {
    const observer = new MutationObserver(listener);
    observer.observe(document.documentElement, { attributeFilter: ['data-theme'] });

    return () => observer.disconnect();
}
