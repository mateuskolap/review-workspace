import type { ReactNode } from 'react';

import { cx } from '@/classes';

export default function KeyboardKey({ children, className }: { children: ReactNode; className?: string }) {
    return (
        <kbd
            className={cx(
                'inline-flex h-5 min-w-5 items-center justify-center rounded border border-b-2 border-border-strong bg-raised px-1 font-mono text-xs text-fg-muted',
                className,
            )}
        >
            {children}
        </kbd>
    );
}
