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

const batchStorageKey = 'batch-model';

/**
 * The model that applies the batch, remembered apart from the one that explains, which may be too light to write code;
 * null leaves the choice to the agent.
 */
export function useBatchModel(models: AgentModel[]): [string | null, (model: string | null) => void] {
    const [model, setModel] = useState<string | null>(() => {
        const saved = localStorage.getItem(batchStorageKey);

        return models.some((candidate) => candidate.id === saved) ? saved : null;
    });

    function pick(next: string | null): void {
        if (next) {
            localStorage.setItem(batchStorageKey, next);
        } else {
            localStorage.removeItem(batchStorageKey);
        }

        setModel(next);
    }

    return [model, pick];
}
