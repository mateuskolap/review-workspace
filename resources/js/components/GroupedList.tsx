import { Link } from '@inertiajs/react';
import type { ComponentProps, HTMLAttributes, LiHTMLAttributes, RefCallback } from 'react';

import { cx } from '@/classes';

/*
 * Apple's inset grouped list: one rounded block of fill, no border, rows split by hairlines that start where the
 * text does. A row that opens something highlights as a rounded pill inside the block, like the items of the glass
 * menus, and sinks a little when pressed. Outer corners of 20 px, rows of 14 px, 6 px apart: concentric.
 */

interface ListProps extends HTMLAttributes<HTMLElement> {
    as?: 'ul' | 'ol';
    ref?: RefCallback<HTMLElement>;
}

export function GroupedList({ as: Tag = 'ul', className, ...props }: ListProps) {
    return <Tag className={cx('flex flex-col rounded-[20px] bg-fill p-1.5', className)} {...props} />;
}

interface ItemProps extends LiHTMLAttributes<HTMLLIElement> {
    /** Where the separator above the row starts: under the text, or under the text that follows an icon tile. */
    inset?: 'text' | 'icon';
    ref?: RefCallback<HTMLElement>;
    'data-index'?: number;
}

export function GroupedListItem({ inset = 'text', className, ...props }: ItemProps) {
    return (
        <li
            className={cx(
                // The separator stays out of the row's flow in every state: hover adds the pseudo-element even on the
                // first row, and as a flex item it would push the row's content aside.
                'relative before:pointer-events-none before:absolute not-first:before:top-0 not-first:before:right-4 not-first:before:h-px not-first:before:bg-separator not-first:before:transition-opacity',
                inset === 'icon' ? 'not-first:before:left-[68px]' : 'not-first:before:left-4',
                // The hairlines around a highlighted row step aside, so the pill reads as one shape.
                'hover:before:opacity-0 focus-within:before:opacity-0 [&:focus-within+li]:before:opacity-0 [&:hover+li]:before:opacity-0',
                className,
            )}
            {...props}
        />
    );
}

/** The layout every row shares. */
export const rowClasses = 'flex items-center gap-4 rounded-[14px] px-4 py-3';

/** A row that opens something: the whole row is the link. */
export function GroupedListLink({ className, ...props }: ComponentProps<typeof Link>) {
    return <Link className={cx(rowClasses, pressable, 'focus-visible:outline-offset-0', className)} {...props} />;
}

/**
 * For a row that holds controls of its own besides the link: put these on the link, and `relative` on the row, and
 * the link's `::after` covers the whole row, so everything but the controls (which sit above it) opens the link.
 */
export const stretchedLink =
    'outline-none after:absolute after:inset-0 after:rounded-[14px] focus-visible:after:outline-2 focus-visible:after:outline-accent';

/** Hover and press for anything drawn on the fill: a row, a card. */
export const pressable =
    'transition-[background-color,scale] duration-150 hover:bg-fill-hover active:scale-[0.985] active:bg-fill-strong motion-reduce:active:scale-100';
