import { usePoll } from '@inertiajs/react';
import { useEffect } from 'react';

/** How often the page asks again, in milliseconds. */
const INTERVAL = 3000;

/** Reads the props again every few seconds while something in the background is about to change them. */
export function useReloadWhile(isWorking: boolean, only: string[]): void {
    const { start, stop } = usePoll(INTERVAL, { only }, { autoStart: false });

    useEffect(() => {
        if (!isWorking) {
            return;
        }

        start();

        return stop;
        // oxlint-disable-next-line react-hooks/exhaustive-deps -- both are the same poll in every render
    }, [isWorking]);
}
