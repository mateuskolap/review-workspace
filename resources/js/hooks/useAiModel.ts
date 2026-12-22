import { useState } from 'react';

import type { AgentModel } from '@/types/models';

const storageKey = 'explanation-model';

/** The model the reviewer picked last, when it is still offered; the agent's default otherwise. */
export function rememberedModel(models: AgentModel[]): string {
    const saved = localStorage.getItem(storageKey);

    return models.some((candidate) => candidate.id === saved) ? (saved as string) : (models[0]?.id ?? '');
}

export function rememberModel(model: string): void {
    localStorage.setItem(storageKey, model);
}

/** The model the reviewer picked for explanations and chats, remembered in the browser; the agent's default until they pick. */
export function useAiModel(models: AgentModel[]): [string, (model: string) => void] {
    const [model, setModel] = useState(() => rememberedModel(models));

    function pick(next: string): void {
        rememberModel(next);
        setModel(next);
    }

    return [model, pick];
}
