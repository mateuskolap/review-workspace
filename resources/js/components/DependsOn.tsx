import { router } from '@inertiajs/react';
import { Waypoints } from 'lucide-react';

import BaseMenu, { BaseMenuItem } from '@/components/BaseMenu';
import type { Step } from '@/types/models';

interface Props {
    reviewId: number;
    /** The steps the step uses, in script order. */
    used: Step[];
}

/** What a step depends on, tucked into a capsule that opens a menu with the steps to jump to. */
export default function DependsOn({ reviewId, used }: Props) {
    if (used.length === 0) {
        return null;
    }

    return (
        <BaseMenu
            icon={Waypoints}
            label={`Depende de ${used.length}`}
            title="Ver os passos de que este depende"
            menuLabel="Passos de que este depende"
            // Above the row's stretched link, so the capsule opens the menu instead of the step...
            className="relative z-10"
        >
            {used.map((step) => (
                <BaseMenuItem
                    key={step.id}
                    onSelect={() =>
                        router.visit(`/reviews/${reviewId}/steps/${step.id}`, {
                            preserveScroll: true,
                            preserveState: true,
                        })
                    }
                >
                    <span className="w-6 shrink-0 text-right font-mono text-code text-fg-subtle tabular-nums">
                        {step.position}
                    </span>
                    <span className="truncate font-mono text-code">{step.symbol_name ?? step.file_path}</span>
                </BaseMenuItem>
            ))}
        </BaseMenu>
    );
}
