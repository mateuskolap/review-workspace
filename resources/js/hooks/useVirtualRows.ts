import { useVirtualizer, type VirtualItem } from '@tanstack/react-virtual';
import { type CSSProperties, type RefCallback, useEffect, useLayoutEffect, useState } from 'react';

interface Options {
    /** Names the list, so coming back to the page finds each row with the height it had. */
    id: string;
    count: number;
    /** The row's likely height in pixels, used until the row is drawn and measured, from the width of the list. */
    estimate: (index: number, width: number) => number;
    keyOf: (index: number) => number;
    /** The space between rows, in pixels, which the list's own styles must match. */
    gap?: number;
    /** The list's padding above and below the rows, in pixels. It replaces the one from its styles. */
    padding: number;
}

interface VirtualRows {
    /** Goes on the list element. */
    ref: RefCallback<HTMLElement>;
    /** Goes on the list element: padding stands in for the rows that are not drawn. */
    style: CSSProperties;
    /** Goes on each row, along with `data-index`. */
    measure: RefCallback<HTMLElement>;
    /** The rows to draw: the ones in view, and a few around them. */
    rows: VirtualItem[];
    /** Whether the list is on the page, so it can scroll. */
    isReady: boolean;
    reveal: (index: number) => void;
}

// The heights measured in each list. Without them, going back would restore the scroll over estimated rows, and
// land on others...
const measured = new Map<string, VirtualItem[]>();

/**
 * Draws only the rows in view of a long list that scrolls with one of its ancestors: a script can have a thousand
 * steps, and drawing them all makes each interaction with the page slow.
 */
export function useVirtualRows({ id, count, estimate, keyOf, gap = 0, padding }: Options): VirtualRows {
    const [list, setList] = useState<HTMLElement | null>(null);
    const [offset, setOffset] = useState(0);

    // What comes before the list in the same scroll can grow and push it down, which resizes an ancestor of both...
    useLayoutEffect(() => {
        const scroller = scrollerOf(list);

        if (!list || !scroller) {
            return;
        }

        const update = () =>
            setOffset(
                Math.round(
                    list.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop,
                ),
            );
        const observer = new ResizeObserver(update);

        for (let element = list.parentElement; element && element !== scroller; element = element.parentElement) {
            observer.observe(element);
        }

        update();

        return () => observer.disconnect();
    }, [list]);

    const virtualizer = useVirtualizer({
        count,
        getScrollElement: () => scrollerOf(list),
        // Off until the list is on the page, so the estimates start from its real width...
        enabled: list !== null,
        estimateSize: (index) => estimate(index, list?.clientWidth ?? 0),
        getItemKey: keyOf,
        gap,
        paddingStart: padding,
        paddingEnd: padding,
        scrollMargin: offset,
        overscan: 8,
        useFlushSync: false,
        initialMeasurementsCache: measured.get(id),
    });

    useEffect(
        () => () => {
            measured.set(id, virtualizer.measurementsCache);
        },
        [id, virtualizer],
    );

    const rows = virtualizer.getVirtualItems();
    const first = rows[0];
    const last = rows[rows.length - 1];
    const total = virtualizer.getTotalSize();

    return {
        ref: setList,
        style: {
            // The virtualizer keeps the view in place by itself; the browser doing it too would move it twice...
            overflowAnchor: 'none',
            paddingTop: first ? first.start - offset : total,
            paddingBottom: last ? total - (last.end - offset) : 0,
        },
        measure: virtualizer.measureElement,
        rows,
        isReady: list !== null,
        reveal: (index) => virtualizer.scrollToIndex(index, { align: 'auto' }),
    };
}

function scrollerOf(element: HTMLElement | null): HTMLElement | null {
    let parent = element?.parentElement ?? null;

    while (parent && !/auto|scroll/.test(getComputedStyle(parent).overflowY)) {
        parent = parent.parentElement;
    }

    return parent;
}
