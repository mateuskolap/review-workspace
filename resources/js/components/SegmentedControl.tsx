import type { LucideIcon } from 'lucide-react';

import { GlassTabs } from '@/components/liquid-glass';

interface Props<T extends string> {
    name: string;
    label: string;
    options: { value: T; label: string; icon?: LucideIcon }[];
    value: T;
    onChange: (value: T) => void;
}

/** One choice among a few, whose selection travels as a Liquid Glass lens. */
export default function SegmentedControl<T extends string>({ name, label, options, value, onChange }: Props<T>) {
    return (
        <GlassTabs
            aria-label={label}
            name={name}
            value={value}
            onValueChange={onChange}
            className="w-full"
            options={options.map(({ value: optionValue, label: optionLabel, icon: Icon }) => ({
                value: optionValue,
                label: optionLabel,
                icon: Icon && <Icon />,
            }))}
        />
    );
}
