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
                'control w-full resize-y rounded-card px-4 py-2.5 text-fg placeholder:text-fg-subtle aria-invalid:border-danger disabled:opacity-50',
                className,
            )}
        />
    );
}
