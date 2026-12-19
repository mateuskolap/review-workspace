import type { LucideIcon } from 'lucide-react';

import { cx } from '@/classes';

interface Props {
    icon: LucideIcon;
    /** 36 px beside a list row, 44 px on a card. */
    size?: 'md' | 'lg';
    className?: string;
}

const sizes = {
    md: 'size-9 rounded-[10px] [&_svg]:size-[18px]',
    lg: 'size-11 rounded-[13px] [&_svg]:size-5',
};

/** An icon on a rounded tile in the accent's soft tint, as Apple's lists and settings show them. */
export default function IconTile({ icon: Icon, size = 'md', className }: Props) {
    return (
        <span
            className={cx(
                'flex shrink-0 items-center justify-center bg-accent-soft text-accent',
                sizes[size],
                className,
            )}
            aria-hidden="true"
        >
            <Icon />
        </span>
    );
}
