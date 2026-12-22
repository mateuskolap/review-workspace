import { cx } from '@/classes';

interface Props {
    label: string;
    value: number;
    total: number;
    className?: string;
}

/** How much of a round is decided, as a thin bar. */
export default function ProgressBar({ label, value, total, className }: Props) {
    const percent = total ? Math.round((value / total) * 100) : 0;

    return (
        <div
            role="progressbar"
            aria-label={label}
            aria-valuenow={percent}
            aria-valuemin={0}
            aria-valuemax={100}
            className={cx('h-1.5 overflow-hidden rounded-full bg-fill-strong', className)}
        >
            <div
                className="h-full rounded-full bg-accent transition-[width] duration-200 motion-reduce:transition-none"
                style={{ width: `${percent}%` }}
            />
        </div>
    );
}
