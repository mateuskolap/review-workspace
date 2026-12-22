import { Link } from '@inertiajs/react';
import { Button } from '@ui-sdk/react/button';
import type { ComponentProps, ReactNode } from 'react';

import { cx } from '@/classes';
import { GlassLayer, GlassSwap } from '@/components/liquid-glass/glass-layer';
import Spinner from '@/components/Spinner';
import { controlGlass } from '@/glass';

interface Props extends Omit<ComponentProps<typeof Button>, 'children' | 'className' | 'render'> {
    variant?: 'primary' | 'secondary' | 'ghost' | 'danger';
    /** 32 px for compact rows, 40 px for the actions of a page or a form. */
    size?: 'sm' | 'md';
    /** An icon before the label, or the whole button when it has no label (give it an aria-label). */
    icon?: ReactNode;
    /** Waits for what a press started: the icon gives way to a spinner, and the button can't be pressed. */
    loading?: boolean;
    /** Renders an Inertia link that looks like the button. */
    href?: string;
    className?: string;
    children?: ReactNode;
}

// The glass takes its colour from these classes and cross-fades to the hover one.
const variants = {
    primary: 'bg-accent text-accent-fg hover:bg-accent-hover',
    secondary: 'control text-fg',
    // No body of its own, so no glass either: a fill that shows up under the pointer, and a springy press.
    ghost: 'springy text-fg-muted hover:bg-fill-hover hover:text-fg',
    danger: 'bg-danger text-danger-fg hover:bg-danger-hover',
};

const sizes = {
    sm: 'h-8 gap-1.5 text-sm [&_svg]:size-3.5',
    md: 'h-10 gap-2 text-base [&_svg]:size-4',
};

const widths = {
    label: { sm: 'px-4', md: 'px-5' },
    icon: { sm: 'w-8', md: 'w-10' },
};

/** The panel's button: a flat capsule that moves like Liquid Glass. */
export default function BaseButton({
    variant = 'secondary',
    size = 'md',
    type = 'button',
    icon,
    loading = false,
    disabled,
    href,
    className,
    children,
    ...props
}: Props) {
    const classes = cx(
        'inline-flex shrink-0 cursor-pointer items-center justify-center rounded-full font-medium whitespace-nowrap select-none disabled:cursor-not-allowed disabled:opacity-50 [&_svg]:shrink-0',
        variants[variant],
        sizes[size],
        widths[children ? 'label' : 'icon'][size],
        className,
    );
    const content = (
        <>
            {variant !== 'ghost' && <GlassLayer material="tinted" optics={controlGlass} />}
            {(icon || loading) && <GlassSwap>{loading ? <Spinner /> : icon}</GlassSwap>}
            {children && <GlassSwap>{children}</GlassSwap>}
        </>
    );

    if (href) {
        return (
            <Link
                href={href}
                data-glass-host=""
                className={classes}
                aria-label={props['aria-label']}
                title={props.title}
            >
                {content}
            </Link>
        );
    }

    return (
        <Button
            {...props}
            disabled={disabled || loading}
            aria-busy={loading || undefined}
            data-glass-host=""
            type={type}
            className={classes}
        >
            {content}
        </Button>
    );
}
