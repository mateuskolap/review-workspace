import { useEffect, useState } from 'react';

/**
 * Whether the page shows a view over the whole screen. While it does, the browser goes full screen too, and leaving
 * the browser's full screen (Esc, or the browser's own control) leaves the view. A browser that refuses still gets
 * the view over the whole window.
 */
export function useFullscreen(): [boolean, (on: boolean) => void] {
    const [isOn, setOn] = useState(false);

    useEffect(() => {
        if (!isOn) {
            return;
        }

        const onChange = () => {
            if (!document.fullscreenElement) {
                setOn(false);
            }
        };

        document.addEventListener('fullscreenchange', onChange);

        return () => {
            document.removeEventListener('fullscreenchange', onChange);
            leave();
        };
    }, [isOn]);

    // The browser only goes full screen right after a click or a key, so the request is made in the handler itself...
    function toggle(on: boolean): void {
        if (on) {
            document.documentElement.requestFullscreen?.().catch(() => undefined);
        } else {
            leave();
        }

        setOn(on);
    }

    return [isOn, toggle];
}

function leave(): void {
    if (document.fullscreenElement) {
        void document.exitFullscreen().catch(() => undefined);
    }
}
