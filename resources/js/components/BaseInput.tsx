import type { ComponentProps } from 'react';

import { cx } from '@/classes';
import { GlassInput } from '@/components/liquid-glass/glass-input';

interface Props extends Omit<ComponentProps<typeof GlassInput>, 'value' | 'onChange' | 'onValueChange'> {
    value: string;
    onChange: (value: string) => void;
    /** Required so every field shows a short example or hint before it is filled in. */
    placeholder: string;
}

/** A short text field of Liquid Glass, with a clear button while it holds text. */
export default function BaseInput({ value, onChange, className, ...props }: Props) {
    return (
        <GlassInput
            {...props}
            size="lg"
            clearLabel="Limpar"
            className={cx('w-full', className)}
            value={value}
            onValueChange={(next: string) => onChange(next)}
        />
    );
}
