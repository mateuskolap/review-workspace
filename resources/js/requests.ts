import { CircleCheck, CircleDashed, CircleX, type LucideIcon, MinusCircle } from 'lucide-react';

import type { PillTone } from '@/components/Pill';
import type { ChangeRequest } from '@/types/models';

/** What became of a request, wherever it shows. */
export const requestStatuses: Record<ChangeRequest['status'], { label: string; tone: PillTone; icon: LucideIcon }> = {
    pending: { label: 'Não enviado', tone: 'neutral', icon: CircleDashed },
    sent: { label: 'Sem avaliação', tone: 'neutral', icon: CircleDashed },
    addressed: { label: 'Atendido', tone: 'success', icon: CircleCheck },
    not_addressed: { label: 'Não atendido', tone: 'danger', icon: CircleX },
    dismissed: { label: 'Dispensado', tone: 'neutral', icon: MinusCircle },
};
