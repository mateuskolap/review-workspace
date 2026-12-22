import type { ComponentProps } from 'react';

import { cx } from '@/classes';
import { GlassInput } from '@/components/liquid-glass/glass-input';
import { controlGlass } from '@/glass';

interface Props extends Omit<ComponentProps<typeof GlassInput>, 'value' | 'onChange' | 'onValueChange'> {
    value: string;
    onChange: (value: string) => void;
    /** Required so every field shows a short example or hint before it is filled in. */
    placeholder: string;
}

/** A short text field, with a clear button that pinches off its end while it holds text. */
export default function BaseInput({ value, onChange, className, inputClassName = 'text-base', ...props }: Props) {
    return (
        <GlassInput
            {...props}
            size="md"
            material="tinted"
            optics={controlGlass}
            clearLabel="Limpar"
            className={cx(
                'control w-full text-fg has-[input:focus-visible]:outline-2 has-[input:focus-visible]:outline-offset-2 has-[input:focus-visible]:outline-accent',
                className,
            )}
            inputClassName={cx('font-normal! placeholder:text-fg-subtle!', inputClassName)}
            value={value}
            onValueChange={(next: string) => onChange(next)}
        />
    );
}
