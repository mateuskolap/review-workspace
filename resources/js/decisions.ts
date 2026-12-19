import { CircleCheck, CircleDashed, CircleHelp, Pencil, Undo2 } from '@lucide/vue';
import type { Component } from 'vue';

import type { Decision } from '@/types/models';

export interface DecisionStyle {
    label: string;
    icon: Component;
    /** Text color for the icon and the label. */
    text: string;
    /** Border and tint of the toolbar button once the decision is picked. */
    active: string;
}

/** How each decision looks wherever it shows: the script, the toolbar, and the progress summary. */
export const decisions: Record<Decision, DecisionStyle> = {
    pending: {
        label: 'Pendente',
        icon: CircleDashed,
        text: 'text-fg-subtle',
        active: 'border-border-strong bg-selected',
    },
    approved: {
        label: 'Aprovado',
        icon: CircleCheck,
        text: 'text-success',
        active: 'border-success/50 bg-success/10',
    },
    change_requested: {
        label: 'Alteração pedida',
        icon: Pencil,
        text: 'text-accent',
        active: 'border-accent/50 bg-accent-soft',
    },
    doubt: {
        label: 'Dúvida',
        icon: CircleHelp,
        text: 'text-warning',
        active: 'border-warning/50 bg-warning-soft',
    },
    revert_requested: {
        label: 'Reversão pedida',
        icon: Undo2,
        text: 'text-danger',
        active: 'border-danger/50 bg-danger/10',
    },
};
