import type { ComponentProps, KeyboardEvent, ReactNode } from 'react';

import { cx } from '@/classes';
import {
    GlassDialog,
    GlassDialogClose,
    GlassDialogContent,
    GlassDialogDescription,
    GlassDialogFooter,
    GlassDialogTitle,
} from '@/components/liquid-glass/glass-dialog';
import { surfaceGlass } from '@/glass';

interface Props {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    title: string;
    description?: ReactNode;
    /** A question to answer before anything else: narrower, and closed only by its answers. */
    alert?: boolean;
    /** The pane's width: the kit's 28rem for a short form, wider for settings and lists, and widest for long texts. */
    width?: 'md' | 'lg' | 'xl';
    /** Keeps the title for screen readers only, for panes that lay out their own top, such as the command palette. */
    bare?: boolean;
    /**
     * Scrolls the content when it is taller than the screen. A short form turns it off: the scrolling box clips the
     * glass of the controls at its edges, which spreads past them to draw its bend.
     */
    scrollable?: boolean;
    /** The answers, written Cancel first: BaseModalClose parts. */
    footer?: ReactNode;
    onKeyDown?: (event: KeyboardEvent<HTMLElement>) => void;
    children?: ReactNode;
}

// The kit's own classes come first in the pane, so ours have to win outright.
const widths = { md: '', lg: 'w-[min(40rem,calc(100%-2rem))]!', xl: 'w-[min(68rem,calc(100%-2rem))]!' };

/** The panel's dialog: a calm pane of glass over the dimmed page, which scrolls its content, never itself. */
export default function BaseModal({
    open,
    onOpenChange,
    title,
    description,
    alert = false,
    width = 'md',
    bare = false,
    scrollable = true,
    footer,
    onKeyDown,
    children,
}: Props) {
    return (
        <GlassDialog alert={alert} open={open} onOpenChange={(next: boolean) => onOpenChange(next)}>
            <GlassDialogContent
                {...surfaceGlass}
                className={cx('rounded-[34px]! text-base! text-fg!', widths[width])}
                onKeyDown={onKeyDown}
            >
                <GlassDialogTitle className={cx('text-lg!', bare && 'sr-only')}>{title}</GlassDialogTitle>
                {description && (
                    <GlassDialogDescription className="text-base! text-fg-muted opacity-100!">
                        {description}
                    </GlassDialogDescription>
                )}
                {children &&
                    (scrollable ? (
                        <div className="-mx-[22px] min-h-0 overflow-y-auto">
                            {/* Clipped, as the glass of a control is drawn past its edges and would count as content to scroll. */}
                            <div className="overflow-clip px-[22px]">{children}</div>
                        </div>
                    ) : (
                        <div>{children}</div>
                    ))}
                {footer && <GlassDialogFooter>{footer}</GlassDialogFooter>}
            </GlassDialogContent>
        </GlassDialog>
    );
}

const answers = {
    primary: 'bg-accent! text-accent-fg! hover:bg-accent-hover! hover:brightness-100!',
    secondary: 'bg-fill-strong! text-fg! hover:bg-fill-hover!',
};

type CloseProps = Omit<ComponentProps<typeof GlassDialogClose>, 'variant'> & { variant?: keyof typeof answers };

/** An answer at the foot of the dialog, in the colours and the height of the page's buttons. */
export function BaseModalClose({ variant = 'secondary', className, ...props }: CloseProps) {
    return <GlassDialogClose className={cx('h-10! text-base! font-medium!', answers[variant], className)} {...props} />;
}
