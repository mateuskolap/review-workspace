import { Link } from '@inertiajs/react';
import { ListTree, TriangleAlert } from 'lucide-react';

import { cx } from '@/classes';
import EmptyState from '@/components/EmptyState';
import DependsOn from '@/components/DependsOn';
import { GroupedList, GroupedListItem, pressable, rowClasses, stretchedLink } from '@/components/GroupedList';
import PartHeading from '@/components/PartHeading';
import Pill from '@/components/Pill';
import Working from '@/components/Working';
import { decisions } from '@/decisions';
import { useArrival } from '@/hooks/useArrival';
import { useVirtualRows } from '@/hooks/useVirtualRows';
import { scriptRows } from '@/parts';
import { changeTypes, dependenciesOf, estimateHeight, isCollapsed, kindLabel, plural } from '@/steps';
import type { Dependencies, RoundPart, RoundStatus, Step } from '@/types/models';

interface Props {
    reviewId: number;
    status: RoundStatus;
    steps: Step[];
    /** Empty when the round is a single script. */
    parts: RoundPart[];
    /** Whether the AI is naming the parts. */
    isNaming: boolean;
    dependencies: Dependencies;
    /** Whether the change is a patch, which doesn't depend on the repository's folder. */
    isPatch: boolean;
}

export default function ReviewScript({ reviewId, status, steps, parts, isNaming, dependencies, isPatch }: Props) {
    const isArriving = useArrival(status === 'analyzing');

    if (status === 'analyzing') {
        return (
            <Working
                card
                icon={ListTree}
                title="Montando o roteiro"
                description="Analisando a mudança e o que depende de quê."
                outline={[
                    ['w-2/5', 'w-3/5'],
                    ['w-1/3', 'w-1/2'],
                    ['w-1/2', 'w-2/3'],
                ]}
            />
        );
    }

    if (status === 'failed') {
        return (
            <div role="alert" className="flex gap-3 rounded-card bg-warning-soft px-5 py-4">
                <TriangleAlert className="mt-0.5 shrink-0 text-warning" aria-hidden="true" />
                <div className="flex flex-col gap-1">
                    <p className="font-medium text-fg">Não foi possível analisar esta mudança.</p>
                    <p className="text-fg-muted">
                        {isPatch
                            ? 'Faça o patch de novo e abra outra revisão com ele.'
                            : 'O repositório pode ter sido movido ou apagado. Confira a pasta e abra uma nova revisão.'}
                    </p>
                </div>
            </div>
        );
    }

    if (steps.length === 0) {
        return <EmptyState title="Nenhum passo na revisão" />;
    }

    return (
        <Script
            // Dividing the script, or putting it back together, makes another list, with other heights...
            key={parts[0]?.id}
            reviewId={reviewId}
            steps={steps}
            parts={parts}
            isNaming={isNaming}
            dependencies={dependencies}
            isArriving={isArriving}
        />
    );
}

function Script({
    reviewId,
    steps,
    parts,
    isNaming,
    dependencies,
    isArriving,
}: Omit<Props, 'status' | 'isPatch'> & { isArriving: boolean }) {
    const rows = scriptRows(steps, parts);
    const list = useVirtualRows({
        count: rows.length,
        id: `script:${steps[0]?.round_id}:${parts[0]?.id}`,
        estimate: (index, width) => {
            const entry = rows[index];

            if ('part' in entry) {
                return 64;
            }

            const { id, symbol_name: name, file_path: path } = entry.step;
            // The other columns, gaps and padding take the rest of the width: more once there is room for the
            // decisions in words, which the container query measures without the list's padding...
            const others = width - 12 < 768 ? 376 : 496;
            const height = estimateHeight(
                name ? [name, path] : [path],
                width - others,
                name ? 26 : 24,
                !!dependencies[id],
            );

            // The kind over the number of lines is the least a row takes...
            return Math.max(height, 64);
        },
        keyOf: (index) => rows[index].key,
        padding: 6,
    });

    return (
        <GroupedList
            as="ol"
            ref={list.ref}
            style={list.style}
            className={cx('@container', isArriving && 'arrive sheen')}
        >
            {list.rows.map((row) => {
                const entry = rows[row.index];

                if ('part' in entry) {
                    return (
                        <GroupedListItem key={entry.key} ref={list.measure} data-index={row.index}>
                            <PartHeading
                                part={entry.part}
                                steps={entry.steps}
                                isNaming={isNaming}
                                className="px-4 pt-4 pb-3"
                            />
                        </GroupedListItem>
                    );
                }

                const step = entry.step;
                const change = changeTypes[step.change_type];
                const decision = decisions[step.decision];
                const used = dependenciesOf(step, steps, dependencies);

                return (
                    <GroupedListItem
                        key={step.id}
                        ref={list.measure}
                        data-index={row.index}
                        aria-posinset={entry.index + 1}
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
                            <span className="flex w-28 shrink-0 flex-col text-right text-sm text-fg-muted">
                                <span>{kindLabel(step)}</span>
                                <span className="tabular-nums">{plural(step.lines_changed, 'linha', 'linhas')}</span>
                            </span>
                            <span
                                title={decision.label}
                                className={cx('flex shrink-0 items-center gap-1.5 @3xl:w-34', decision.text)}
                            >
                                <decision.icon aria-hidden="true" />
                                <span className="sr-only @3xl:not-sr-only">{decision.label}</span>
                            </span>
                        </div>
                    </GroupedListItem>
                );
            })}
        </GroupedList>
    );
}
