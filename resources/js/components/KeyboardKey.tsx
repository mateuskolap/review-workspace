import type { ReactNode } from 'react';

import { cx } from '@/classes';

export default function KeyboardKey({ children, className }: { children: ReactNode; className?: string }) {
    return (
        <kbd
            className={cx(
                'inline-flex h-5 min-w-5 items-center justify-center rounded-[6px] bg-current/10 px-1.5 font-mono text-xs font-normal',
                className,
            )}
        >
            {children}
        </kbd>
    );
}
