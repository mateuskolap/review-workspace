import type { HTMLAttributes } from 'react';

import { cx } from '@/classes';

export type PillTone = 'neutral' | 'accent' | 'success' | 'danger';

interface Props extends HTMLAttributes<HTMLSpanElement> {
    tone?: PillTone;
}

// Soft fills under coloured words, no border: the capsule shape of the glass controls, quieter.
const tones: Record<PillTone, string> = {
    neutral: 'bg-fill-strong text-fg-muted',
    accent: 'bg-accent-soft text-accent',
    success: 'bg-success/12 text-success',
    danger: 'bg-danger/12 text-danger',
};

/** A short label (a status, a kind, a branch) in a capsule. */
export default function Pill({ tone = 'neutral', className, ...props }: Props) {
    return (
        <span
            className={cx(
                'inline-flex shrink-0 items-center gap-1.5 rounded-full px-2.5 py-0.5 text-sm font-medium [&_svg]:size-3.5 [&_svg]:shrink-0',
                tones[tone],
                className,
            )}
            {...props}
        />
    );
}
