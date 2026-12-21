import { Link } from '@inertiajs/react';
import { useEffect, useRef } from 'react';

import { cx } from '@/classes';
import DependsOn from '@/components/DependsOn';
import { pressable, stretchedLink } from '@/components/GroupedList';
import { decisions } from '@/decisions';
import { explanationStatuses } from '@/explanations';
import { dependenciesOf, isCollapsed } from '@/steps';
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
                const explanation = step.explanation_status && explanationStatuses[step.explanation_status];
                const isCurrent = step.id === currentId;
                const used = dependenciesOf(step, steps, dependencies);

                return (
                    <li key={step.id}>
                        <div
                            className={cx(
                                'relative flex items-start gap-2.5 rounded-[14px] py-2.5 pr-2.5 pl-1.5',
                                pressable,
                                isCurrent && 'bg-fill-strong hover:bg-fill-strong',
                            )}
                            data-current-step={isCurrent ? '' : undefined}
                        >
                            <span className="w-6 shrink-0 pt-px text-right font-mono text-code text-fg-muted tabular-nums">
                                {step.position}
                            </span>
                            <span className="flex min-w-0 flex-1 flex-col items-start gap-1.5">
                                <Link
                                    href={`/reviews/${reviewId}/steps/${step.id}`}
                                    preserveScroll
                                    preserveState
                                    // A click with a modifier opens another tab instead of navigating...
                                    onClick={(event) =>
                                        (clicked.current = !(
                                            event.ctrlKey ||
                                            event.metaKey ||
                                            event.shiftKey ||
                                            event.altKey
                                        ))
                                    }
                                    className={cx('flex max-w-full min-w-0 flex-col', stretchedLink)}
                                    aria-current={isCurrent ? 'step' : undefined}
                                >
                                    <span
                                        className={cx(
                                            'font-mono text-code break-all',
                                            isCollapsed(step) ? 'text-fg-muted' : 'font-medium text-fg',
                                        )}
                                    >
                                        {stepLabel(step)}
                                    </span>
                                    <span className="font-mono text-code break-all text-fg-muted">
                                        {step.file_path}
                                    </span>
                                </Link>
                                <DependsOn reviewId={reviewId} used={used} />
                            </span>
                            <span className="flex shrink-0 items-center gap-1.5 pt-0.5">
                                {explanation && (
                                    <span className="flex" title={explanation.label}>
                                        <explanation.icon className={explanation.className} aria-hidden="true" />
                                        <span className="sr-only">{explanation.label}</span>
                                    </span>
                                )}
                                <span className={cx('flex', decision.text)} title={decision.label}>
                                    <decision.icon aria-hidden="true" />
                                    <span className="sr-only">{decision.label}</span>
                                </span>
                            </span>
                        </div>
                    </li>
                );
            })}
        </ol>
    );
}
