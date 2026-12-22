import { useState } from 'react';

import type { AgentModel } from '@/types/models';

const storageKey = 'explanation-model';

/** The model the reviewer picked for explanations and chats, remembered in the browser; the agent's default until they pick. */
export function useAiModel(models: AgentModel[]): [string, (model: string) => void] {
    const [model, setModel] = useState(() => {
        const saved = localStorage.getItem(storageKey);

        return models.some((candidate) => candidate.id === saved) ? (saved as string) : (models[0]?.id ?? '');
    });

    function pick(next: string): void {
        localStorage.setItem(storageKey, next);
        setModel(next);
    }

    return [model, pick];
}
