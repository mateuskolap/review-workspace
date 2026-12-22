import { MessagesSquare } from 'lucide-react';
import { type ReactNode, type RefObject, useLayoutEffect, useRef, useState } from 'react';

import { cx } from '@/classes';
import ChatComposer from '@/components/ChatComposer';
import ChatMessages from '@/components/ChatMessages';
import IconTile from '@/components/IconTile';
import type { AgentModel, Message } from '@/types/models';

/** What the chat is about: the step on the screen, or the whole review. */
export type Chat = 'step' | 'review';

interface Props {
    chat: Chat;
    onChatChange: (chat: Chat) => void;
    /** The step on the screen. */
    stepId: number;
    messages: Message[];
    models: AgentModel[];
    /** The model of the next explanation or answer. */
    model: string;
    onModelChange: (model: string) => void;
    /** Questions are asked only while the round is open. */
    canAsk: boolean;
    sending: boolean;
    /** Sends a question, and says whether it went through. */
    onAsk: (question: string) => Promise<boolean>;
    composer: RefObject<HTMLTextAreaElement | null>;
    /** The step's explanation, over its chat. */
    children: ReactNode;
}

/** Tells one conversation from another, so each keeps its own draft and place. */
function subjectOf(chat: Chat, stepId: number): string {
    return chat === 'step' ? `step-${stepId}` : 'review';
}

/** How close to the end counts as reading the end, in pixels. */
const END_MARGIN = 80;

/** The column of the AI: the step's explanation and chat, or the chat about the whole review. */
export default function AiColumn({
    chat,
    onChatChange,
    stepId,
    messages,
    models,
    model,
    onModelChange,
    canAsk,
    sending,
    onAsk,
    composer,
    children,
}: Props) {
    const [drafts, setDrafts] = useState<Record<string, string>>({});
    const subject = subjectOf(chat, stepId);
    const draft = drafts[subject] ?? '';
    const setDraft = (text: string) => setDrafts((current) => ({ ...current, [subject]: text }));

    const isAnswering = messages.some((message) => message.status === 'generating');
    const canSend = canAsk && !sending && !isAnswering && draft.trim() !== '';

    // The column follows an answer as it grows, unless the reviewer went back to read something above...
    const scroller = useRef<HTMLDivElement>(null);
    const followsEnd = useRef(false);

    useLayoutEffect(() => {
        const element = scroller.current;

        // A step opens at its explanation, and the review's chat at its last message...
        followsEnd.current = chat === 'review';
        element?.scrollTo({ top: followsEnd.current ? element.scrollHeight : 0 });
    }, [subject, chat]);

    const last = messages.at(-1);
    const written =
        last && `${last.id}:${last.status}:${last.content.length}:${last.events.length}:${last.events.at(-1)?.status}`;

    useLayoutEffect(() => {
        if (written && followsEnd.current) {
            scroller.current?.scrollTo({ top: scroller.current.scrollHeight });
        }
    }, [written]);

    /** What is being written goes along to the other chat, unless that one has a draft of its own. */
    function changeChat(next: Chat): void {
        const target = subjectOf(next, stepId);

        if (next !== chat && !drafts[target]) {
            setDrafts((current) => ({ ...current, [subject]: '', [target]: draft }));
        }

        onChatChange(next);
    }

    async function send(): Promise<void> {
        if (!canSend) {
            return;
        }

        followsEnd.current = true;

        if (await onAsk(draft)) {
            setDraft('');
        }
    }

    return (
        // In a short or zoomed window the parts don't fit together: the messages keep a readable height and the column
        // itself scrolls, instead of cutting them and the question off...
        <section aria-label="IA" className="flex min-h-0 min-w-0 flex-1 flex-col overflow-x-hidden overflow-y-auto">
            <div
                ref={scroller}
                className="relative flex min-h-48 flex-1 flex-col gap-6 overflow-y-auto p-4"
                onScroll={({ currentTarget: element }) => {
                    followsEnd.current = element.scrollHeight - element.scrollTop - element.clientHeight < END_MARGIN;
                }}
            >
                {chat === 'step' && children}

                {messages.length > 0 ? (
                    <section
                        aria-labelledby="chat-title"
                        className={cx('flex flex-col gap-4', chat === 'step' && 'border-t border-border pt-6')}
                    >
                        <h2 id="chat-title" className="font-semibold text-fg">
                            {chat === 'step' ? 'Conversa sobre o passo' : 'Conversa sobre a revisão'}
                        </h2>
                        <ChatMessages messages={messages} models={models} />
                    </section>
                ) : (
                    chat === 'review' && (
                        <div className="my-auto flex flex-col items-center gap-3 px-2 text-center">
                            <IconTile icon={MessagesSquare} size="lg" />
                            <h2 className="font-semibold text-fg">Conversa sobre a revisão</h2>
                            <p className="max-w-xs text-fg-muted">
                                A IA conhece o roteiro inteiro, lê o código e pode rodar comandos, como os testes, mas
                                não edita nada.
                            </p>
                        </div>
                    )
                )}
            </div>

            <ChatComposer
                chat={chat}
                onChatChange={changeChat}
                models={models}
                model={model}
                onModelChange={onModelChange}
                draft={draft}
                onDraftChange={setDraft}
                canAsk={canAsk}
                canSend={canSend}
                isAnswering={isAnswering}
                onSend={() => void send()}
                field={composer}
            />
        </section>
    );
}
