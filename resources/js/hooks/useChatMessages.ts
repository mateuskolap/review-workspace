import { useCallback, useState } from 'react';

import type { Message } from '@/types/models';

interface ChatMessages {
    /** Takes a message the server pushed: a new one, or an answer that grew. */
    receive: (message: Message) => void;
    /** The page's messages of a chat, with the answers still being written as last pushed. */
    merge: (messages: Message[]) => Message[];
}

/**
 * Keeps the answers the AI is writing as they grow, over the messages the page has. Once the page itself has an answer
 * that ended, that one wins; a message the page doesn't have yet comes with its next read.
 */
export function useChatMessages(): ChatMessages {
    const [pushed, setPushed] = useState<Record<number, Message>>({});

    const receive = useCallback((message: Message) => {
        setPushed((current) => ({ ...current, [message.id]: message }));
    }, []);

    const merge = (messages: Message[]) =>
        messages.map((message) => (message.status === 'generating' ? (pushed[message.id] ?? message) : message));

    return { receive, merge };
}
