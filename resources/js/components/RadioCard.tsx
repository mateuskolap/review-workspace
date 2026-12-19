import { Check } from 'lucide-react';
import type { ReactNode } from 'react';

interface Props<T extends string> {
    name: string;
    value: T;
    label: string;
    checked: boolean;
    onChange: (value: T) => void;
    children: ReactNode;
}

export default function RadioCard<T extends string>({ name, value, label, checked, onChange, children }: Props<T>) {
    return (
        <label className="group relative flex cursor-pointer flex-col gap-2 rounded-lg border border-border bg-canvas p-3 transition-colors duration-150 hover:border-border-strong has-checked:border-accent has-checked:bg-accent-soft/40 has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-accent">
            <input
                type="radio"
                className="sr-only"
                name={name}
                value={value}
                checked={checked}
                onChange={() => onChange(value)}
            />
            <span className="flex items-center justify-between gap-2 text-sm font-medium text-fg">
                {label}
                <Check className="size-3.5 text-accent opacity-0 transition-opacity group-has-checked:opacity-100" />
            </span>
            {children}
        </label>
    );
}
