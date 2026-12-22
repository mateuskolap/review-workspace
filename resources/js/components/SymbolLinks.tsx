import { router } from '@inertiajs/react';
import { type LucideIcon } from 'lucide-react';

import BaseMenu, { BaseMenuItem } from '@/components/BaseMenu';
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

/** The symbols on one side of a step's uses, in a capsule that opens a menu. The ones that changed lead to
 *  their step; the others only say where they are. */
export default function SymbolLinks({ reviewId, label, icon: Icon, links, steps }: Props) {
    if (links.length === 0) {
        return null;
    }

    const positions = new Map(steps.map((step) => [step.id, step.position]));

    return (
        <BaseMenu icon={Icon} label={`${label} ${links.length}`} menuLabel={label}>
            {links.map((link) => {
                const position = link.linked_step_id === null ? undefined : positions.get(link.linked_step_id);
                const location = `${link.file_path}:${link.line}`;

                return (
                    <BaseMenuItem
                        key={link.id}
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
                        <span className="w-6 shrink-0 text-right font-mono text-code text-fg-subtle tabular-nums">
                            {position ?? ''}
                        </span>
                        <span className="min-w-0 truncate font-mono text-code">{link.symbol_name}</span>
                        <span className="ml-auto min-w-0 shrink truncate pl-3 font-mono text-code text-fg-subtle">
                            {location}
                        </span>
                    </BaseMenuItem>
                );
            })}
        </BaseMenu>
    );
}
