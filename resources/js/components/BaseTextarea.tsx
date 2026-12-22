import type { TextareaHTMLAttributes } from 'react';

interface Props extends Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, 'value' | 'onChange'> {
    value: string;
    onChange: (value: string) => void;
    placeholder: string;
    ref?: React.Ref<HTMLTextAreaElement>;
}

export default function BaseTextarea({ value, onChange, rows = 5, ...props }: Props) {
    return (
        <textarea
            {...props}
            rows={rows}
            value={value}
            onChange={(event) => onChange(event.target.value)}
            className="w-full resize-y rounded-card control px-4 py-2.5 text-fg placeholder:text-fg-subtle aria-invalid:border-danger disabled:opacity-50"
        />
    );
}
