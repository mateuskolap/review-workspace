import { type RefObject, useEffect, useRef, useState } from 'react';

const noStep = Symbol('no step');

export interface ChangeNavigation {
    /** The change in view, counted from zero. */
    current: number;
    total: number;
    next: () => void;
    previous: () => void;
}

/**
 * Moves through the step's changes, each a run of added or removed lines in the code under `root`. A new `step`
 * starts again at its first change, which the code already opens on; a new `layout` (the code drawn again, as when
 * the view goes full screen) brings the change in view back into sight.
 */
export function useChangeNavigation(
    root: RefObject<HTMLElement | null>,
    step: unknown,
    layout: unknown,
): ChangeNavigation {
    const [current, setCurrent] = useState(0);
    const [total, setTotal] = useState(0);
    // Starts on no step, so the first run settles on the first change without scrolling the page...
    const shown = useRef<{ step: unknown; index: number }>({ step: noStep, index: 0 });

    useEffect(() => {
        const changes = changesIn(root.current);

        setTotal(changes.length);

        if (shown.current.step !== step) {
            shown.current = { step, index: 0 };
            setCurrent(0);

            return;
        }

        const change = changes[Math.min(shown.current.index, changes.length - 1)];

        if (change) {
            reveal(change, 'instant');
        }
    }, [root, step, layout]);

    function go(offset: number): void {
        const changes = changesIn(root.current);

        if (changes.length === 0) {
            return;
        }

        const index = Math.min(Math.max(shown.current.index + offset, 0), changes.length - 1);

        shown.current = { step, index };
        setCurrent(index);
        setTotal(changes.length);
        reveal(changes[index], prefersReducedMotion() ? 'instant' : 'smooth');
    }

    return { current, total, next: () => go(1), previous: () => go(-1) };
}

/** The first line of each run of changed lines. */
function changesIn(root: HTMLElement | null): HTMLElement[] {
    if (!root) {
        return [];
    }

    return [...root.querySelectorAll<HTMLElement>('[data-change]')].filter(
        (line) => !line.previousElementSibling?.hasAttribute('data-change'),
    );
}

/** Scrolls a change to where the code opens on it: a little below the top, with code above it to read. */
function reveal(line: HTMLElement, behavior: ScrollBehavior): void {
    const box = line.closest<HTMLElement>('[data-code-box]');

    if (box && box.scrollHeight > box.clientHeight) {
        box.scrollTo({ top: line.offsetTop - box.clientHeight / 4, behavior });
        box.scrollIntoView({ block: 'nearest', behavior });
    } else {
        line.scrollIntoView({ block: 'center', behavior });
    }
}

function prefersReducedMotion(): boolean {
    return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}
