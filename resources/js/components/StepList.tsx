import { Link } from '@inertiajs/react';
import { useEffect, useRef } from 'react';

import { cx } from '@/classes';
import { pressable } from '@/components/GroupedList';
import { decisions } from '@/decisions';
import { dependenciesOf, dependsOnLabel } from '@/steps';
import type { Dependencies, Step } from '@/types/models';

interface Props {
    reviewId: number;
    steps: Step[];
    dependencies: Dependencies;
    currentId: number;
}

function stepLabel(step: Step): string {
    if (step.kind === 'generated') {
        return 'Gerado';
    }

    return step.symbol_name ?? 'Bloco';
}

export default function StepList({ reviewId, steps, dependencies, currentId }: Props) {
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
        <ol className="flex flex-col gap-0.5 p-1.5">
            {steps.map((step) => {
                const decision = decisions[step.decision];
                const isCurrent = step.id === currentId;
                const used = dependenciesOf(step, steps, dependencies);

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
                                'flex items-start gap-2.5 rounded-[14px] py-2.5 pr-2.5 pl-1.5 focus-visible:outline-offset-0',
                                pressable,
                                isCurrent && 'bg-fill-strong hover:bg-fill-strong',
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
                                {used.length > 0 && (
                                    <span className="text-fg-muted tabular-nums">{dependsOnLabel(used)}</span>
                                )}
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
