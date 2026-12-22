import { cx } from '@/classes';

/** The light that runs around the drop of `Working`, alone and the size of an icon: for a wait on a line or in a control. */
export default function Spinner({ className }: { className?: string }) {
    return <span className={cx('spinner', className)} aria-hidden="true" />;
}
