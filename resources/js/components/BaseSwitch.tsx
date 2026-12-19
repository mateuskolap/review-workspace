import type { ReactNode } from 'react';

interface Props {
    checked: boolean;
    onChange: (checked: boolean) => void;
    children: ReactNode;
}

export default function BaseSwitch({ checked, onChange, children }: Props) {
    return (
        <button
            type="button"
            role="switch"
            aria-checked={checked}
            className="group flex w-full items-center justify-between gap-4 rounded-lg text-left"
            onClick={() => onChange(!checked)}
        >
            <span className="flex flex-col gap-0.5">{children}</span>
            <span
                className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors duration-150 ${checked ? 'bg-accent' : 'bg-border-strong'}`}
            >
                <span
                    className={`size-4 rounded-full bg-raised shadow-sm transition-transform duration-150 ${checked ? 'translate-x-4.5' : 'translate-x-0.5'}`}
                />
            </span>
        </button>
    );
}
