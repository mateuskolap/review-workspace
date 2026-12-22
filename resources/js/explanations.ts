import { CircleAlert, Clock, Sparkles } from 'lucide-react';
import type { ComponentType } from 'react';

import Spinner from '@/components/Spinner';
import type { ExplanationStatus } from '@/types/models';

export interface ExplanationStyle {
    label: string;
    icon: ComponentType<{ className?: string }>;
    /** The icon's color. */
    className: string;
}

/** How each state of a step's explanation shows in the script. */
export const explanationStatuses: Record<ExplanationStatus, ExplanationStyle> = {
    queued: { label: 'Explicação na fila', icon: Clock, className: 'text-fg-subtle' },
    generating: {
        label: 'Gerando a explicação',
        icon: Spinner,
        className: 'text-accent',
    },
    ready: { label: 'Explicação pronta', icon: Sparkles, className: 'text-fg-subtle' },
    failed: { label: 'A explicação falhou', icon: CircleAlert, className: 'text-danger' },
};
