import { SegmentedControl as SegmentedControlRoot, SegmentedControlItem } from '@ui-sdk/react/segmented-control';
import type { LucideIcon } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';

import { cx } from '@/classes';
import { GlassLens } from '@/components/liquid-glass';
import { useTheme } from '@/hooks/useAppearance';

interface Props<T extends string> {
    name: string;
    label: string;
    options: { value: T; label: string; icon?: LucideIcon }[];
    value: T;
    onChange: (value: T) => void;
}

/**
 * One choice among a few, whose selection travels as a lens. It is the kit's GlassTabs put together here, because one
 * of these picks the theme: a lens paints the picked label in the colour it read before it left, which in the other
 * theme is white on white. So a new theme starts a new lens, and the selection moves once that one is ready.
 */
export default function SegmentedControl<T extends string>({ name, label, options, value, onChange }: Props<T>) {
    const theme = useTheme();
    const root = useRef<HTMLDivElement>(null);
    const [lens, setLens] = useState({ theme, value });
    const picked = lens.theme === theme ? value : lens.value;

    if (lens.theme === theme && lens.value !== value) {
        setLens({ theme, value });
    }

    // Dragged there, or still on its way from another choice: the selection is not sent back to travel again.
    useLayoutEffect(() => {
        if (root.current && 'glassMoving' in root.current.dataset) {
            setLens({ theme, value });
        }
        // oxlint-disable-next-line react-hooks/exhaustive-deps -- only a new theme replaces the lens
    }, [theme]);

    // The lens only travels once its own observer has seen it on the screen, and observers answer in the order they
    // were created: this one comes after.
    useEffect(() => {
        if (!root.current || lens.theme === theme) {
            return;
        }

        const observer = new IntersectionObserver(() => setLens({ theme, value }));
        observer.observe(root.current);

        return () => observer.disconnect();
    }, [lens, theme, value]);

    return (
        <SegmentedControlRoot<T>
            ref={root}
            aria-label={label}
            name={name}
            value={picked}
            onValueChange={(next) => {
                if (next !== null) {
                    onChange(next);
                }
            }}
            orientation="horizontal"
            data-glass-host=""
            className="relative isolate inline-flex w-full items-center gap-1 rounded-full bg-fill p-1"
        >
            <GlassLens key={theme} value={picked} orientation="horizontal" />
            {options.map(({ value: option, label: optionLabel, icon: Icon }) => (
                <SegmentedControlItem
                    key={option}
                    value={option}
                    className={cx(
                        'relative inline-flex h-8 flex-1 cursor-pointer items-center justify-center gap-1.5 rounded-full px-3.5 text-sm font-semibold whitespace-nowrap outline-none select-none focus-visible:ring-2 focus-visible:ring-accent [&_svg]:size-4 [&_svg]:shrink-0',
                        // Only the others fade between colours, and one stops fading as it is picked: the lens would read it halfway.
                        option === picked
                            ? 'text-fg transition-none [[data-glass-traveling]_&]:text-fg-muted'
                            : 'text-fg-muted transition-colors duration-200 hover:text-fg [[data-glass-moving]_&]:transition-none',
                    )}
                >
                    {option === picked && (
                        <span
                            aria-hidden="true"
                            data-glass-highlight=""
                            className="absolute inset-0 rounded-full bg-control shadow-[0_0_0_1px_var(--control-border)] [[data-glass-moving]_&]:opacity-0"
                        />
                    )}
                    {Icon && (
                        <span className="relative z-20 flex">
                            <Icon />
                        </span>
                    )}
                    <span className="relative z-20">{optionLabel}</span>
                </SegmentedControlItem>
            ))}
        </SegmentedControlRoot>
    );
}
