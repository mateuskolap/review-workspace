import type { ReactNode } from 'react';

import { cx } from '@/classes';

interface Props {
    title: string;
    description?: string;
    meta?: ReactNode;
    actions?: ReactNode;
    /** For a page laid out in two columns, whose content is wider: the header lines up with it. */
    wide?: boolean;
}

export default function PageHeader({ title, description, meta, actions, wide = false }: Props) {
    return (
        // The main area makes room for the reopen button when the sidebar is closed; the header takes that room back
        // for its border and pads itself by the same amount, so its content stays where it was...
        <header className="border-b border-border transition-[margin,padding] duration-200 ease-out sidebar-closed:-ml-12 sidebar-closed:pl-12">
            <div
                className={cx(
                    'mx-auto flex w-full items-end justify-between gap-6 px-8 pt-8 pb-6',
                    wide ? 'max-w-[100rem]' : 'max-w-5xl',
                )}
            >
                <div className="flex flex-col gap-1.5">
                    <h1 className="text-2xl font-semibold tracking-tight text-fg">{title}</h1>
                    {description && <p className="max-w-prose text-fg-muted">{description}</p>}
                    {meta}
                </div>
                {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
            </div>
        </header>
    );
}
