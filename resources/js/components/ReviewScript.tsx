import { Link } from '@inertiajs/react';
import { LoaderCircle, TriangleAlert } from 'lucide-react';

import { cx } from '@/classes';
import EmptyState from '@/components/EmptyState';
import DependsOn from '@/components/DependsOn';
import { GroupedList, GroupedListItem, pressable, rowClasses, stretchedLink } from '@/components/GroupedList';
import Pill from '@/components/Pill';
import { decisions } from '@/decisions';
import { useVirtualRows } from '@/hooks/useVirtualRows';
import { changeTypes, dependenciesOf, estimateHeight, isCollapsed, kindLabel, plural } from '@/steps';
import type { Dependencies, RoundStatus, Step } from '@/types/models';

interface Props {
    reviewId: number;
    status: RoundStatus;
    steps: Step[];
    dependencies: Dependencies;
}

export default function ReviewScript({ reviewId, status, steps, dependencies }: Props) {
    if (status === 'analyzing') {
        return (
            <div role="status" className="flex items-center gap-3 rounded-[20px] bg-fill px-5 py-6 text-fg-muted">
                <LoaderCircle className="motion-safe:animate-spin" aria-hidden="true" />
                Analisando a mudança e montando o roteiro…
            </div>
        );
    }

    if (status === 'failed') {
        return (
            <div role="alert" className="flex gap-3 rounded-[20px] bg-warning-soft px-5 py-4">
                <TriangleAlert className="mt-0.5 shrink-0 text-warning" aria-hidden="true" />
                <div className="flex flex-col gap-1">
                    <p className="font-medium text-fg">Não foi possível analisar esta mudança.</p>
                    <p className="text-fg-muted">
                        O repositório pode ter sido movido ou apagado. Confira a pasta e abra uma nova revisão.
                    </p>
                </div>
            </div>
        );
    }

    if (steps.length === 0) {
        return <EmptyState title="Nenhum passo na revisão" />;
    }

    return <Script reviewId={reviewId} steps={steps} dependencies={dependencies} />;
}

function Script({ reviewId, steps, dependencies }: Omit<Props, 'status'>) {
    const list = useVirtualRows({
        count: steps.length,
        id: `script:${steps[0]?.round_id}`,
        estimate: (index, width) => {
            const { id, symbol_name: name, file_path: path } = steps[index];
            // The other columns, gaps and padding take 600 px of the width...
            const height = estimateHeight(
                name ? [name, path] : [path],
                width - 600,
                name ? 26 : 24,
                !!dependencies[id],
            );

            return Math.max(height, 48);
        },
        keyOf: (index) => steps[index].id,
        padding: 6,
    });

    return (
        <GroupedList as="ol" ref={list.ref} style={list.style}>
            {list.rows.map((row) => {
                const step = steps[row.index];
                const change = changeTypes[step.change_type];
                const decision = decisions[step.decision];
                const used = dependenciesOf(step, steps, dependencies);

                return (
                    <GroupedListItem
                        key={step.id}
                        ref={list.measure}
                        data-index={row.index}
                        aria-posinset={row.index + 1}
                        aria-setsize={steps.length}
                        className={cx(isCollapsed(step) && 'text-fg-muted')}
                    >
                        <div className={cx(rowClasses, pressable, 'relative')}>
                            <span className="w-7 shrink-0 text-right font-mono text-code text-fg-muted tabular-nums">
                                {step.position}
                            </span>
                            <Pill tone={change.tone} className="w-28 justify-center">
                                <change.icon aria-hidden="true" />
                                {change.label}
                            </Pill>
                            <span className="flex min-w-0 flex-1 flex-col items-start gap-1.5">
                                <Link
                                    href={`/reviews/${reviewId}/steps/${step.id}`}
                                    className={cx('flex min-w-0 max-w-full flex-col gap-0.5', stretchedLink)}
                                >
                                    {step.symbol_name && (
                                        <span className="font-mono text-code font-medium break-all text-fg">
                                            {step.symbol_name}
                                        </span>
                                    )}
                                    <span className="font-mono text-code break-all text-fg-muted">
                                        {step.file_path}
                                    </span>
                                </Link>
                                <DependsOn reviewId={reviewId} used={used} />
                            </span>
                            <Pill className="w-28 justify-center font-normal">{kindLabel(step)}</Pill>
                            <span className="w-24 shrink-0 text-right text-fg-muted tabular-nums">
                                {plural(step.lines_changed, 'linha', 'linhas')}
                            </span>
                            <span className={cx('flex w-32 shrink-0 items-center gap-1.5', decision.text)}>
                                <decision.icon aria-hidden="true" />
                                {decision.label}
                            </span>
                        </div>
                    </GroupedListItem>
                );
            })}
        </GroupedList>
    );
}
