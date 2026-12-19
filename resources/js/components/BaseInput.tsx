import type { InputHTMLAttributes } from 'react';

import { cx } from '@/classes';

interface Props extends Omit<InputHTMLAttributes<HTMLInputElement>, 'value' | 'onChange'> {
    value: string;
    onChange: (value: string) => void;
    /** Required so every field shows a short example or hint before it is filled in. */
    placeholder: string;
    ref?: React.Ref<HTMLInputElement>;
}

export default function BaseInput({ value, onChange, className, ...props }: Props) {
    return (
        <input
            {...props}
            value={value}
            onChange={(event) => onChange(event.target.value)}
            className={cx(
                'h-9 w-full rounded-md border border-border-strong bg-canvas px-3 text-fg transition-colors duration-150 placeholder:text-fg-subtle hover:border-fg-subtle aria-invalid:border-danger disabled:opacity-60',
                className,
            )}
        />
    );
}
