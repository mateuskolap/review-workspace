import { Link } from '@inertiajs/react';
import type { ButtonHTMLAttributes, Ref } from 'react';

import { cx } from '@/classes';

interface Props extends ButtonHTMLAttributes<HTMLButtonElement> {
    variant?: 'primary' | 'secondary' | 'ghost' | 'danger';
    size?: 'md' | 'icon';
    /** Renders an Inertia link that looks like a button. */
    href?: string;
    ref?: Ref<HTMLButtonElement>;
}

const variants = {
    primary: 'bg-accent text-accent-fg hover:bg-accent-hover',
    secondary: 'border border-border-strong bg-raised text-fg hover:bg-selected',
    ghost: 'text-fg-muted hover:bg-selected hover:text-fg',
    danger: 'bg-danger text-danger-fg hover:bg-danger-hover',
};

const sizes = {
    md: 'h-8 gap-2 px-3 text-base',
    icon: 'size-8',
};

export default function BaseButton({
    variant = 'secondary',
    size = 'md',
    type = 'button',
    href,
    className,
    ...props
}: Props) {
    const classes = cx(
        'inline-flex shrink-0 items-center justify-center rounded-md font-medium transition-colors duration-150 disabled:pointer-events-none disabled:opacity-50',
        variants[variant],
        sizes[size],
        className,
    );

    if (href) {
        return (
            <Link href={href} className={classes} aria-label={props['aria-label']} title={props.title}>
                {props.children}
            </Link>
        );
    }

    return <button type={type} className={classes} {...props} />;
}
