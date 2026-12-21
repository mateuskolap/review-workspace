import { router } from '@inertiajs/react';
import { ChevronDown, Waypoints } from 'lucide-react';

import { cx } from '@/classes';
import {
    GlassDropdownMenu,
    GlassDropdownMenuContent,
    GlassDropdownMenuItem,
    GlassDropdownMenuTrigger,
} from '@/components/liquid-glass/glass-dropdown-menu';
import type { Step } from '@/types/models';

interface Props {
    reviewId: number;
    /** The steps the step uses, in script order. */
    used: Step[];
    className?: string;
}

/** What a step depends on, tucked into a capsule that opens a glass menu with the steps to jump to. */
export default function DependsOn({ reviewId, used, className }: Props) {
    if (used.length === 0) {
        return null;
    }

    return (
        <GlassDropdownMenu>
            <GlassDropdownMenuTrigger asChild>
                <button
                    type="button"
                    title="Ver os passos de que este depende"
                    className={cx(
                        // Above the row's stretched link, so the capsule opens the menu instead of the step...
                        'group relative z-10 inline-flex shrink-0 cursor-pointer items-center gap-1.5 self-start rounded-full bg-fill-strong px-2.5 py-0.5 text-sm font-medium text-fg-muted',
                        'transition-[background-color,color,scale] duration-150 hover:bg-accent-soft hover:text-accent aria-expanded:bg-accent-soft aria-expanded:text-accent active:scale-95 motion-reduce:active:scale-100',
                        '[&_svg]:size-3.5 [&_svg]:shrink-0',
                        className,
                    )}
                >
                    <Waypoints aria-hidden="true" />
                    <span className="tabular-nums">Depende de {used.length}</span>
                    <ChevronDown
                        className="transition-transform duration-200 group-aria-expanded:rotate-180"
                        aria-hidden="true"
                    />
                </button>
            </GlassDropdownMenuTrigger>
            <GlassDropdownMenuContent
                align="start"
                aria-label="Passos de que este depende"
                // The capsule is not a glass control, so the menu has no anchor to swell out of: it is the kit's
                // plain frosted list. Said outright, because the kit only falls back to it on its own while no other
                // glass popup is on the page, and beside one (like a BaseSelect) the list would wait forever...
                data-glass-off=""
                className="max-w-[min(30rem,90vw)] !text-fg"
            >
                {used.map((step) => (
                    <GlassDropdownMenuItem
                        key={step.id}
                        onSelect={() =>
                            router.visit(`/reviews/${reviewId}/steps/${step.id}`, {
                                preserveScroll: true,
                                preserveState: true,
                            })
                        }
                    >
                        <span className="w-6 shrink-0 text-right font-mono text-code opacity-60 tabular-nums">
                            {step.position}
                        </span>
                        <span className="truncate font-mono text-code">{step.symbol_name ?? step.file_path}</span>
                    </GlassDropdownMenuItem>
                ))}
            </GlassDropdownMenuContent>
        </GlassDropdownMenu>
    );
}
