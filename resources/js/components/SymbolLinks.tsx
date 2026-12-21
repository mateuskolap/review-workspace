import { router } from '@inertiajs/react';
import { ChevronDown, type LucideIcon } from 'lucide-react';

import { cx } from '@/classes';
import {
    GlassDropdownMenu,
    GlassDropdownMenuContent,
    GlassDropdownMenuItem,
    GlassDropdownMenuTrigger,
} from '@/components/liquid-glass/glass-dropdown-menu';
import type { Step, StepLink } from '@/types/models';

interface Props {
    reviewId: number;
    /** What the capsule says before the count, such as "Quem chama". */
    label: string;
    icon: LucideIcon;
    links: StepLink[];
    /** The round's steps, to number the links that lead to one. */
    steps: Step[];
}

/** The symbols on one side of a step's uses, in a capsule that opens a glass menu. The ones that changed lead to
 *  their step; the others only say where they are. */
export default function SymbolLinks({ reviewId, label, icon: Icon, links, steps }: Props) {
    if (links.length === 0) {
        return null;
    }

    const positions = new Map(steps.map((step) => [step.id, step.position]));

    return (
        <GlassDropdownMenu>
            <GlassDropdownMenuTrigger asChild>
                <button
                    type="button"
                    title={`${label}: ${links.length}`}
                    className={cx(
                        'group inline-flex shrink-0 cursor-pointer items-center gap-1.5 self-start rounded-full bg-fill-strong px-2.5 py-0.5 text-sm font-medium text-fg-muted',
                        'transition-[background-color,color,scale] duration-150 hover:bg-accent-soft hover:text-accent aria-expanded:bg-accent-soft aria-expanded:text-accent active:scale-95 motion-reduce:active:scale-100',
                        '[&_svg]:size-3.5 [&_svg]:shrink-0',
                    )}
                >
                    <Icon aria-hidden="true" />
                    <span className="tabular-nums">
                        {label} {links.length}
                    </span>
                    <ChevronDown
                        className="transition-transform duration-200 group-aria-expanded:rotate-180"
                        aria-hidden="true"
                    />
                </button>
            </GlassDropdownMenuTrigger>
            <GlassDropdownMenuContent
                align="start"
                aria-label={label}
                // The capsule is not a glass control, so the menu has no anchor to swell out of: it is the kit's
                // plain frosted list. Said outright, because the kit only falls back to it on its own while no other
                // glass popup is on the page, and beside one (like a BaseSelect) the list would wait forever...
                data-glass-off=""
                className="max-h-[60vh] max-w-[min(36rem,90vw)] overflow-y-auto !text-fg"
            >
                {links.map((link) => {
                    const position = link.linked_step_id === null ? undefined : positions.get(link.linked_step_id);
                    const location = `${link.file_path}:${link.line}`;

                    return (
                        <GlassDropdownMenuItem
                            key={link.id}
                            className="data-[disabled]:opacity-70"
                            disabled={position === undefined}
                            title={position === undefined ? `${location} (sem alteração nesta rodada)` : location}
                            onSelect={() =>
                                link.linked_step_id !== null &&
                                router.visit(`/reviews/${reviewId}/steps/${link.linked_step_id}`, {
                                    preserveScroll: true,
                                    preserveState: true,
                                })
                            }
                        >
                            <span className="w-6 shrink-0 text-right font-mono text-code opacity-60 tabular-nums">
                                {position ?? ''}
                            </span>
                            <span className="min-w-0 truncate font-mono text-code">{link.symbol_name}</span>
                            <span className="ml-auto min-w-0 shrink truncate pl-3 font-mono text-code font-normal opacity-60">
                                {location}
                            </span>
                        </GlassDropdownMenuItem>
                    );
                })}
            </GlassDropdownMenuContent>
        </GlassDropdownMenu>
    );
}
