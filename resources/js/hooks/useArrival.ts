import { useEffect, useState } from 'react';

/** Longer than the entrance of a result, with the wait of its last blocks. */
const ENTRANCE = 1600;

/**
 * Whether a result just arrived, after the reviewer saw the wait for it: true while it makes its entrance. One that was
 * already there when the page opened, or that belongs to another `subject` on the same page, just shows.
 */
export function useArrival(isWaiting: boolean, subject: number | string = ''): boolean {
    const [seen, setSeen] = useState({ subject, hasWaited: isWaiting });

    if (seen.subject !== subject || (isWaiting && !seen.hasWaited)) {
        setSeen({ subject, hasWaited: isWaiting });
    }

    const isArriving = seen.subject === subject && seen.hasWaited && !isWaiting;

    // It ends, so what is only drawn later, such as the rows of a long list as it scrolls, doesn't make an entrance too...
    useEffect(() => {
        if (!isArriving) {
            return;
        }

        const timer = setTimeout(() => setSeen({ subject, hasWaited: false }), ENTRANCE);

        return () => clearTimeout(timer);
    }, [isArriving, subject]);

    return isArriving;
}
