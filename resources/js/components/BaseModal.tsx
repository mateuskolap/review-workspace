import { AlertDialogBackdrop, AlertDialogContent } from '@ui-sdk/react/alert-dialog';
import { DialogBackdrop, DialogContent } from '@ui-sdk/react/dialog';
import type { ComponentProps, KeyboardEvent, ReactNode } from 'react';

import { cx } from '@/classes';
import {
    GlassDialog,
    GlassDialogClose,
    GlassDialogDescription,
    GlassDialogFooter,
    GlassDialogTitle,
} from '@/components/liquid-glass/glass-dialog';
import Spinner from '@/components/Spinner';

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

const widths = {
    alert: 'w-[min(20rem,calc(100%-2rem))]',
    md: 'w-[min(28rem,calc(100%-2rem))]',
    lg: 'w-[min(40rem,calc(100%-2rem))]',
    xl: 'w-[min(68rem,calc(100%-2rem))]',
};

/**
 * The panel's dialog: a calm pane over the dimmed page, which scrolls its content, never itself.
 *
 * It is the kit's dialog but for the pane, which is plain CSS. The kit draws every glass on one canvas, as large as the
 * largest of them, and WebKit copies all of it for each glass of each frame: a pane that size made every button of the
 * page five times as slow to draw, and the dialog itself stutter as it opened.
 */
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
    const Backdrop = alert ? AlertDialogBackdrop : DialogBackdrop;
    const Content = alert ? AlertDialogContent : DialogContent;

    return (
        <GlassDialog alert={alert} open={open} onOpenChange={(next: boolean) => onOpenChange(next)}>
            {/* The glass of the page pictures what is behind it as it is, not the dialog over it. */}
            <Backdrop data-glass-skip="" className="modal-backdrop" />
            <Content
                data-glass-skip=""
                className={cx('modal-surface', widths[alert ? 'alert' : width])}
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
            </Content>
        </GlassDialog>
    );
}

const answers = {
    primary: 'bg-accent! text-accent-fg! hover:bg-accent-hover! hover:brightness-100!',
    secondary: 'bg-fill-strong! text-fg! hover:bg-fill-hover!',
};

type CloseProps = Omit<ComponentProps<typeof GlassDialogClose>, 'variant' | 'children'> & {
    children: ReactNode;
    variant?: keyof typeof answers;
    /** The form it submits is on its way to the server. */
    loading?: boolean;
};

/** An answer at the foot of the dialog, in the colours and the height of the page's buttons. */
export function BaseModalClose({
    variant = 'secondary',
    loading = false,
    disabled,
    className,
    children,
    ...props
}: CloseProps) {
    const content = (isWaiting: boolean) =>
        isWaiting ? (
            <span className="inline-flex items-center gap-2">
                <Spinner />
                {children}
            </span>
        ) : (
            children
        );

    return (
        <GlassDialogClose
            className={cx('h-10! text-base! font-medium!', answers[variant], className)}
            disabled={disabled || loading}
            aria-busy={loading || undefined}
            {...props}
        >
            {/* The kit's submit is a plain button, which knows nothing of an action of its own... */}
            {props.type === 'submit' ? content(loading) : ({ pending }) => content(loading || pending)}
        </GlassDialogClose>
    );
}
