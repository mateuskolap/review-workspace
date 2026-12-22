import type { TextareaHTMLAttributes } from 'react';

import { cx } from '@/classes';

interface Props extends Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, 'value' | 'onChange'> {
    value: string;
    onChange: (value: string) => void;
    placeholder: string;
    ref?: React.Ref<HTMLTextAreaElement>;
}

export default function BaseTextarea({ value, onChange, rows = 5, className, ...props }: Props) {
    return (
        <textarea
            {...props}
            rows={rows}
            value={value}
            onChange={(event) => onChange(event.target.value)}
            className={cx(
                'w-full resize-y rounded-md border border-border-strong bg-canvas px-3 py-2 text-fg transition-colors duration-150 placeholder:text-fg-subtle hover:border-fg-subtle aria-invalid:border-danger disabled:opacity-60',
                className,
            )}
        />
    );
}
