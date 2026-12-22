import { CircleAlert, Clock, LoaderCircle, Sparkles, type LucideIcon } from 'lucide-react';

import type { ExplanationStatus } from '@/types/models';

export interface ExplanationStyle {
    label: string;
    icon: LucideIcon;
    /** Classes for the icon: its color, and its motion while the explanation is being written. */
    className: string;
}

/** How each state of a step's explanation shows in the script. */
export const explanationStatuses: Record<ExplanationStatus, ExplanationStyle> = {
    queued: { label: 'Explicação na fila', icon: Clock, className: 'text-fg-subtle' },
    generating: {
        label: 'Gerando a explicação',
        icon: LoaderCircle,
        className: 'animate-spin text-accent motion-reduce:animate-none',
    },
    ready: { label: 'Explicação pronta', icon: Sparkles, className: 'text-fg-subtle' },
    failed: { label: 'A explicação falhou', icon: CircleAlert, className: 'text-danger' },
};
