import { CircleCheck } from 'lucide-react';

import { cx } from '@/classes';
import { formatMinutes } from '@/format';
import { filesOf, minutesOf } from '@/parts';
import type { RoundPart, Step } from '@/types/models';

interface Props {
    part: RoundPart;
    /** The steps of the part. */
    steps: Step[];
    /** Whether the AI is naming the parts; until it does, the part goes by its files. */
    isNaming: boolean;
    className?: string;
}

/** Opens a part of the script: what it is about, and how much of it is left. */
export default function PartHeading({ part, steps, isNaming, className }: Props) {
    const decided = steps.filter((step) => step.decision !== 'pending').length;
    const isDone = decided === steps.length;
    const minutes = minutesOf(steps);
    const name = part.title ?? filesOf(steps);

    return (
        <div className={cx('flex flex-col gap-0.5', className)}>
            <p className="flex flex-wrap items-center gap-x-1.5 text-sm text-fg-muted tabular-nums">
                {isDone && <CircleCheck className="size-3.5 shrink-0 text-success" aria-hidden="true" />}
                <span>Parte {part.position}</span>
                <span aria-hidden="true">·</span>
                <span>
                    {decided} de {steps.length} decididos
                </span>
                {minutes !== null && (
                    <>
                        <span aria-hidden="true">·</span>
                        <span>{formatMinutes(minutes)}</span>
                    </>
                )}
            </p>
            <h3 className={cx('font-semibold break-words text-fg', !part.title && isNaming && 'shimmer')}>{name}</h3>
        </div>
    );
}
