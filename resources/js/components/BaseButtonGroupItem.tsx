import type { ComponentProps, PointerEvent } from 'react';

import { cx } from '@/classes';
import { GlassButtonGroupItem } from '@/components/liquid-glass';

/**
 * An action of a `GlassButtonGroup`. The group's glass answers for the whole body, so each item
 * adds light of its own (`glass-item` in app.css): a glow that follows the pointer, and a press
 * that springs back. An item that is a picked choice (`aria-pressed`) keeps the fill its caller gives it.
 */
export default function BaseButtonGroupItem({
    className,
    onPointerMove,
    ...props
}: ComponentProps<typeof GlassButtonGroupItem>) {
    const follow = (event: PointerEvent<HTMLButtonElement>) => {
        const box = event.currentTarget.getBoundingClientRect();
        event.currentTarget.style.setProperty('--x', `${event.clientX - box.left}px`);
        event.currentTarget.style.setProperty('--y', `${event.clientY - box.top}px`);
        onPointerMove?.(event);
    };

    return <GlassButtonGroupItem className={cx('glass-item', className)} onPointerMove={follow} {...props} />;
}
