import { Link } from '@inertiajs/react';
import { LoaderCircle, TriangleAlert } from 'lucide-react';

import { cx } from '@/classes';
import EmptyState from '@/components/EmptyState';
import { decisions } from '@/decisions';
import { changeTypes, kindLabel, plural } from '@/steps';
import type { RoundStatus, Step } from '@/types/models';

interface Props {
    reviewId: number;
    status: RoundStatus;
    steps: Step[];
}

export default function ReviewScript({ reviewId, status, steps }: Props) {
    if (status === 'analyzing') {
        return (
            <div
                role="status"
                className="flex items-center gap-3 rounded-2xl border border-border bg-raised px-5 py-6 text-fg-muted"
            >
                <LoaderCircle className="motion-safe:animate-spin" aria-hidden="true" />
                Analisando a mudança e montando o roteiro…
            </div>
        );
    }

    if (status === 'failed') {
        return (
            <div role="alert" className="flex gap-3 rounded-2xl border border-warning/40 bg-warning-soft px-5 py-4">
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

    return (
        <ol className="divide-y divide-border overflow-hidden rounded-2xl border border-border bg-raised">
            {steps.map((step) => {
                const change = changeTypes[step.change_type];
                const decision = decisions[step.decision];

                return (
                    <li
                        key={step.id}
                        className={cx(
                            'border-l-[3px] transition-colors focus-within:bg-selected motion-reduce:transition-none',
                            change.row,
                            step.kind === 'generated' && 'text-fg-muted',
                        )}
                    >
                        <Link
                            href={`/reviews/${reviewId}/steps/${step.id}`}
                            className="flex items-center gap-4 py-3.5 pr-5 pl-[17px] focus-visible:-outline-offset-2"
                        >
                            <span className="w-8 shrink-0 text-right font-mono text-code text-fg-muted tabular-nums">
                                {step.position}
                            </span>
                            <span
                                className={cx(
                                    'inline-flex w-28 shrink-0 items-center justify-center gap-1.5 rounded-md border px-2 py-0.5 text-sm font-medium',
                                    change.badge,
                                )}
                            >
                                <change.icon className="size-4 shrink-0" aria-hidden="true" />
                                {change.label}
                            </span>
                            <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                                {step.symbol_name && (
                                    <span className="font-mono text-code font-medium break-all text-fg">
                                        {step.symbol_name}
                                    </span>
                                )}
                                <span className="font-mono text-code break-all text-fg-muted">{step.file_path}</span>
                            </span>
                            <span className="w-20 shrink-0 rounded-md border border-border px-2 py-0.5 text-center text-sm text-fg-muted">
                                {kindLabel(step)}
                            </span>
                            <span className="w-24 shrink-0 text-right text-fg-muted tabular-nums">
                                {plural(step.lines_changed, 'linha', 'linhas')}
                            </span>
                            <span className={cx('flex w-32 shrink-0 items-center gap-1.5', decision.text)}>
                                <decision.icon aria-hidden="true" />
                                {decision.label}
                            </span>
                        </Link>
                    </li>
                );
            })}
        </ol>
    );
}
