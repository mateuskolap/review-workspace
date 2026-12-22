import { Toolbar, ToolbarButton } from '@ui-sdk/react/toolbar';
import {
    type ComponentProps,
    createContext,
    type HTMLAttributes,
    type PointerEvent,
    type ReactElement,
    type ReactNode,
    use,
} from 'react';

import { cx } from '@/classes';
import { GlassLayer, GlassSwap } from '@/components/liquid-glass/glass-layer';
import { controlGlass } from '@/glass';

type Size = 'sm' | 'md';

const SizeContext = createContext<Size>('md');

// The hairline and the padding fit inside the height, so a group is exactly as tall as the button beside it.
const bodies: Record<Size, string> = { sm: 'h-8 p-px', md: 'h-10 p-[3px]' };

const items: Record<Size, string> = {
    sm: 'h-7 min-w-7 gap-1.5 px-3 text-sm [&_svg]:size-3.5',
    md: 'h-8 min-w-8 gap-2 px-3.5 text-base [&_svg]:size-4',
};

interface GroupProps extends Omit<HTMLAttributes<HTMLDivElement>, 'children' | 'className'> {
    'aria-label': string;
    size?: Size;
    disabled?: boolean;
    className?: string;
    children: ReactNode;
}

/** Related actions in one capsule, with a single tab stop and the arrow keys between them. */
export default function BaseButtonGroup({ size = 'md', className, children, ...props }: GroupProps) {
    return (
        <Toolbar
            {...props}
            data-glass-host=""
            className={cx(
                'control inline-flex shrink-0 items-center rounded-full font-medium whitespace-nowrap text-fg select-none',
                bodies[size],
                className,
            )}
        >
            <GlassLayer material="tinted" optics={controlGlass} />
            <SizeContext value={size}>{children}</SizeContext>
        </Toolbar>
    );
}

interface ItemProps extends Omit<ComponentProps<typeof ToolbarButton>, 'children' | 'className' | 'render'> {
    /** Renders the item on this element, such as an Inertia link, instead of a button. */
    render?: ReactElement;
    className?: string;
    children: ReactNode;
}

/**
 * An action of the group. The group's glass answers for the whole body, so each item adds a light of its own
 * (`glass-item` in app.css): a soft fill that follows the pointer, and a press that springs back.
 */
export function BaseButtonGroupItem({ className, children, onPointerMove, ...props }: ItemProps) {
    const size = use(SizeContext);

    const follow = (event: PointerEvent<HTMLButtonElement>) => {
        const box = event.currentTarget.getBoundingClientRect();
        event.currentTarget.style.setProperty('--x', `${event.clientX - box.left}px`);
        event.currentTarget.style.setProperty('--y', `${event.clientY - box.top}px`);
        onPointerMove?.(event);
    };

    return (
        <ToolbarButton
            {...props}
            onPointerMove={follow}
            className={cx(
                'glass-item inline-flex shrink-0 cursor-pointer items-center justify-center rounded-full disabled:pointer-events-none disabled:opacity-50 aria-disabled:pointer-events-none aria-disabled:opacity-50 [&_svg]:shrink-0',
                items[size],
                className,
            )}
        >
            <GlassSwap>{children}</GlassSwap>
        </ToolbarButton>
    );
}

/** Text between the items, such as a count. */
export function BaseButtonGroupText({ className, ...props }: HTMLAttributes<HTMLSpanElement>) {
    return (
        <span
            className={cx('inline-flex shrink-0 items-center justify-center', items[use(SizeContext)], className)}
            {...props}
        />
    );
}
