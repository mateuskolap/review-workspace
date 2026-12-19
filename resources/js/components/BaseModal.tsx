import type { KeyboardEvent, ReactNode } from 'react';

import { cx } from '@/classes';
import {
    GlassDialog,
    GlassDialogContent,
    GlassDialogDescription,
    GlassDialogFooter,
    GlassDialogTitle,
} from '@/components/liquid-glass/glass-dialog';

interface Props {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    title: string;
    description?: string;
    /** The pane's width: the kit's 28rem for a short form, wider for settings and lists. */
    width?: 'md' | 'lg';
    /** Keeps the title for screen readers only, for panes that lay out their own top, such as the command palette. */
    bare?: boolean;
    /** The answers, written Cancel first: GlassDialogClose parts. */
    footer?: ReactNode;
    onKeyDown?: (event: KeyboardEvent<HTMLElement>) => void;
    children?: ReactNode;
}

// The kit's own width class comes first in the pane, so a wider one has to win outright.
const widths = { md: '', lg: 'w-[min(40rem,calc(100%-2rem))]!' };

/** The panel's dialog: a Liquid Glass pane over the dimmed page, which scrolls its content, never itself. */
export default function BaseModal({
    open,
    onOpenChange,
    title,
    description,
    width = 'md',
    bare = false,
    footer,
    onKeyDown,
    children,
}: Props) {
    return (
        <GlassDialog open={open} onOpenChange={(next) => onOpenChange(next)}>
            <GlassDialogContent className={widths[width]} onKeyDown={onKeyDown}>
                <GlassDialogTitle className={cx(bare && 'sr-only')}>{title}</GlassDialogTitle>
                {description && <GlassDialogDescription>{description}</GlassDialogDescription>}
                {children && <div className="-mx-[22px] min-h-0 overflow-y-auto px-[22px]">{children}</div>}
                {footer && <GlassDialogFooter>{footer}</GlassDialogFooter>}
            </GlassDialogContent>
        </GlassDialog>
    );
}
