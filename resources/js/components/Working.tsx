import type { LucideIcon } from 'lucide-react';

import { cx } from '@/classes';

interface Props {
    icon: LucideIcon;
    title: string;
    description: string;
    /** The shape of what is coming: the widths of the lines in each of its paragraphs. */
    outline: string[][];
    /** On a card of its own, for a wait that is not inside one already. */
    card?: boolean;
}

/** An area of the page still on its way: a drop of glass with light running around it, over the outline of what is coming. */
export default function Working({ icon: Icon, title, description, outline, card = false }: Props) {
    return (
        <div
            role="status"
            className={cx('flex animate-fade-in flex-col gap-5', card && 'rounded-card bg-fill px-5 py-5')}
        >
            <div className="flex items-center gap-4">
                <span className="drop" aria-hidden="true">
                    <span className="drop-body">
                        <Icon />
                    </span>
                </span>
                <div className="flex min-w-0 flex-col gap-0.5">
                    <p className="shimmer font-medium text-fg">{title}</p>
                    <p className="text-sm text-fg-muted">{description}</p>
                </div>
            </div>
            <div className="shimmer flex flex-col gap-5" aria-hidden="true">
                {outline.map((lines, paragraph) => (
                    <div key={paragraph} className="flex flex-col gap-2.5">
                        {lines.map((width, line) => (
                            <span key={line} className={cx('h-2.5 rounded-full bg-fill-strong', width)} />
                        ))}
                    </div>
                ))}
            </div>
        </div>
    );
}
