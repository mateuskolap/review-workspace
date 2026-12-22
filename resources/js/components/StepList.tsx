import { Link } from '@inertiajs/react';
import { memo, useEffect, useRef } from 'react';

import { cx } from '@/classes';
import DependsOn from '@/components/DependsOn';
import { pressable, stretchedLink } from '@/components/GroupedList';
import PartHeading from '@/components/PartHeading';
import { decisions } from '@/decisions';
import { explanationStatuses } from '@/explanations';
import { useVirtualRows } from '@/hooks/useVirtualRows';
import { scriptRows } from '@/parts';
import { dependenciesOf, estimateHeight, isCollapsed } from '@/steps';
import type { Dependencies, RoundPart, Step } from '@/types/models';

interface Props {
    reviewId: number;
    steps: Step[];
    /** Empty when the round is a single script. */
    parts: RoundPart[];
    /** Whether the AI is naming the parts. */
    isNaming: boolean;
    dependencies: Dependencies;
    currentId: number;
}

function stepLabel(step: Step): string {
    if (step.kind === 'generated') {
        return 'Gerado';
    }

    return step.symbol_name ?? 'Bloco';
}

/** Memoized, so typing or opening something else on the page never draws the script again. */
export default memo(function StepList({ reviewId, steps, parts, isNaming, dependencies, currentId }: Props) {
    const rows = scriptRows(steps, parts);
    const list = useVirtualRows({
        count: rows.length,
        id: `steps:${steps[0]?.round_id}:${parts[0]?.id}`,
        estimate: (index, width) => {
            const entry = rows[index];

            if ('part' in entry) {
                return 60;
            }

            const { step } = entry;

            // The row's number, icon, gaps and padding take 88 px of the width...
            return estimateHeight([stepLabel(step), step.file_path], width - 88, 20, !!dependencies[step.id]);
        },
        keyOf: (index) => rows[index].key,
        gap: 2,
        padding: 6,
    });
    const current = rows.findIndex((entry) => entry.key === currentId);
    const { isReady, reveal } = list;

    // A click picks something already in view, so the list must stay exactly where it is; only the keyboard
    // and a freshly loaded page bring the current step into view...
    const clicked = useRef(false);

    useEffect(() => {
        if (clicked.current) {
            clicked.current = false;

            return;
        }

        if (isReady && current >= 0) {
            reveal(current);
        }
        // Only a new current step scrolls the list, never a new read of the same steps...
        // oxlint-disable-next-line react/exhaustive-deps
    }, [currentId, isReady]);

    return (
        <ol ref={list.ref} style={list.style} className="flex flex-col gap-0.5 px-1.5">
            {list.rows.map((row) => {
                const entry = rows[row.index];

                if ('part' in entry) {
                    return (
                        <li key={entry.key} ref={list.measure} data-index={row.index}>
                            <PartHeading
                                part={entry.part}
                                steps={entry.steps}
                                isNaming={isNaming}
                                className={cx('px-2.5 pb-2', row.index === 0 ? 'pt-2' : 'pt-5')}
                            />
                        </li>
                    );
                }

                const step = entry.step;
                const decision = decisions[step.decision];
                const explanation = step.explanation_status && explanationStatuses[step.explanation_status];
                const isCurrent = step.id === currentId;
                const used = dependenciesOf(step, steps, dependencies);

                return (
                    <li
                        key={step.id}
                        ref={list.measure}
                        data-index={row.index}
                        aria-posinset={entry.index + 1}
                        aria-setsize={steps.length}
                    >
                        <div
                            className={cx(
                                'relative flex items-start gap-2.5 rounded-row py-2.5 pr-2.5 pl-1.5',
                                pressable,
                                isCurrent && 'bg-fill-strong hover:bg-fill-strong',
                            )}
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
                                        <explanation.icon className={explanation.className} />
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
});
