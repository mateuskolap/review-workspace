import { Link } from '@inertiajs/react';
import type { ComponentProps, ReactNode } from 'react';

import { cx } from '@/classes';
import { GlassButton } from '@/components/liquid-glass';

interface Props extends Omit<
    ComponentProps<typeof GlassButton>,
    'material' | 'size' | 'icon' | 'iconPosition' | 'tint' | 'asChild'
> {
    variant?: 'primary' | 'secondary' | 'ghost' | 'danger';
    /** 32 px for compact rows, 40 px for the actions of a page or a form. */
    size?: 'sm' | 'md';
    /** An icon before the label, or the whole button when it has no label (give it an aria-label). */
    icon?: ReactNode;
    /** Renders an Inertia link wearing the button's glass. */
    href?: string;
}

// Over the panel's flat surfaces clear glass would read as a grey pill, so every variant but the quiet one is tinted.
const variants = {
    primary: { material: 'tinted', className: 'bg-accent text-accent-fg' },
    secondary: { material: 'tinted', className: 'bg-raised text-fg' },
    ghost: { material: 'clear', className: 'text-fg-muted' },
    danger: { material: 'tinted', className: 'bg-danger text-danger-fg' },
} as const;

const iconOnly = { sm: 'w-8 !px-0', md: 'w-10 !px-0' };

/** The panel's button, drawn by Liquid Glass. */
export default function BaseButton({
    variant = 'secondary',
    size = 'md',
    type = 'button',
    icon,
    href,
    className,
    children,
    ...props
}: Props) {
    const { material, className: colors } = variants[variant];
    const classes = cx(colors, !children && iconOnly[size], className);
    const content = children ?? icon;
    const glass = {
        material,
        size,
        icon: children ? icon : undefined,
        iconPosition: 'start' as const,
        tint: variant === 'ghost' ? 0 : undefined,
        className: classes,
    };

    if (href) {
        return (
            <GlassButton {...glass} asChild>
                <Link href={href} aria-label={props['aria-label']} title={props.title}>
                    {content}
                </Link>
            </GlassButton>
        );
    }

    return (
        <GlassButton {...glass} {...props} type={type}>
            {content}
        </GlassButton>
    );
}
