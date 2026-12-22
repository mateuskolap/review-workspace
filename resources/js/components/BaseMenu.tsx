import { Menu, MenuContent, MenuItem, MenuTrigger } from '@ui-sdk/react/menu';
import { ChevronDown, type LucideIcon } from 'lucide-react';
import type { ComponentProps, ReactNode } from 'react';

import { cx } from '@/classes';

interface Props {
    icon: LucideIcon;
    /** What the capsule says. */
    label: string;
    title?: string;
    /** Names the list for screen readers. */
    menuLabel: string;
    className?: string;
    children: ReactNode;
}

/** A small capsule that opens a menu, on the same surface as the lists of BaseSelect. */
export default function BaseMenu({ icon: Icon, label, title, menuLabel, className, children }: Props) {
    return (
        <Menu>
            <MenuTrigger
                title={title}
                className={cx(
                    'springy group inline-flex shrink-0 cursor-pointer items-center gap-1.5 self-start rounded-full bg-fill-strong px-2.5 py-0.5 text-sm font-medium text-fg-muted hover:bg-accent-soft hover:text-accent aria-expanded:bg-accent-soft aria-expanded:text-accent [&_svg]:size-3.5 [&_svg]:shrink-0',
                    className,
                )}
            >
                <Icon aria-hidden="true" />
                <span className="tabular-nums">{label}</span>
                <ChevronDown
                    className="transition-transform duration-200 group-aria-expanded:rotate-180"
                    aria-hidden="true"
                />
            </MenuTrigger>
            <MenuContent
                align="start"
                sideOffset={8}
                aria-label={menuLabel}
                className="menu-surface max-h-[60vh] max-w-[min(36rem,90vw)] min-w-44 overflow-y-auto"
            >
                {children}
            </MenuContent>
        </Menu>
    );
}

export function BaseMenuItem({ className, ...props }: ComponentProps<typeof MenuItem> & { className?: string }) {
    return <MenuItem className={cx('menu-item', className)} {...props} />;
}
