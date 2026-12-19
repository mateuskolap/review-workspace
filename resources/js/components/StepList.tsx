import { Link } from '@inertiajs/react';
import { useEffect, useRef } from 'react';

import { cx } from '@/classes';
import { decisions } from '@/decisions';
import type { Step } from '@/types/models';

interface Props {
    reviewId: number;
    steps: Step[];
    currentId: number;
}

function stepLabel(step: Step): string {
    if (step.kind === 'generated') {
        return 'Gerado';
    }

    return step.symbol_name ?? 'Bloco';
}

export default function StepList({ reviewId, steps, currentId }: Props) {
    // A click picks something already in view, so the list must stay exactly where it is; only the keyboard
    // and a freshly loaded page bring the current step into view...
    const clicked = useRef(false);

    useEffect(() => {
        if (clicked.current) {
            clicked.current = false;

            return;
        }

        document.querySelector('[data-current-step]')?.scrollIntoView({ block: 'nearest' });
    }, [currentId]);

    return (
        <ol className="flex flex-col">
            {steps.map((step) => {
                const decision = decisions[step.decision];
                const isCurrent = step.id === currentId;

                return (
                    <li key={step.id}>
                        <Link
                            href={`/reviews/${reviewId}/steps/${step.id}`}
                            preserveScroll
                            preserveState
                            // A click with a modifier opens another tab instead of navigating...
                            onClick={(event) =>
                                (clicked.current = !(event.ctrlKey || event.metaKey || event.shiftKey || event.altKey))
                            }
                            className={cx(
                                'flex items-start gap-3 border-l-[3px] px-3 py-2.5 transition-colors duration-150 hover:bg-selected/60 focus-visible:-outline-offset-2',
                                isCurrent ? 'border-l-accent bg-selected' : 'border-l-transparent',
                            )}
                            aria-current={isCurrent ? 'step' : undefined}
                            data-current-step={isCurrent ? '' : undefined}
                        >
                            <span className="w-6 shrink-0 pt-px text-right font-mono text-code text-fg-muted tabular-nums">
                                {step.position}
                            </span>
                            <span className="flex min-w-0 flex-1 flex-col">
                                <span
                                    className={cx(
                                        'font-mono text-code break-all',
                                        step.kind === 'generated' ? 'text-fg-muted' : 'font-medium text-fg',
                                    )}
                                >
                                    {stepLabel(step)}
                                </span>
                                <span className="font-mono text-code break-all text-fg-muted">{step.file_path}</span>
                            </span>
                            <span className={cx('flex shrink-0 pt-0.5', decision.text)}>
                                <decision.icon aria-hidden="true" />
                                <span className="sr-only">{decision.label}</span>
                            </span>
                        </Link>
                    </li>
                );
            })}
        </ol>
    );
}
