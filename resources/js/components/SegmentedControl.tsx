import type { LucideIcon } from 'lucide-react';

interface Props<T extends string> {
    name: string;
    label: string;
    options: { value: T; label: string; icon?: LucideIcon }[];
    value: T;
    onChange: (value: T) => void;
}

export default function SegmentedControl<T extends string>({ name, label, options, value, onChange }: Props<T>) {
    return (
        <div role="radiogroup" aria-label={label} className="flex rounded-lg border border-border bg-canvas p-0.5">
            {options.map(({ value: optionValue, label: optionLabel, icon: Icon }) => (
                <label
                    key={optionValue}
                    className="relative flex h-8 flex-1 cursor-pointer items-center justify-center gap-1.5 rounded-md text-sm text-fg-muted transition-colors duration-150 hover:text-fg has-checked:bg-raised has-checked:text-fg has-checked:shadow-sm has-checked:ring-1 has-checked:ring-border-strong has-focus-visible:outline-2 has-focus-visible:outline-accent"
                >
                    <input
                        type="radio"
                        className="sr-only"
                        name={name}
                        value={optionValue}
                        checked={optionValue === value}
                        onChange={() => onChange(optionValue)}
                    />
                    {Icon && <Icon className="size-4" />}
                    {optionLabel}
                </label>
            ))}
        </div>
    );
}
