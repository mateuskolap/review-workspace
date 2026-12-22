import { ArrowUp } from 'lucide-react';
import { type KeyboardEvent, type ReactNode, type RefObject, useLayoutEffect, useRef, useState } from 'react';

import { cx } from '@/classes';
import BaseButton from '@/components/BaseButton';
import BaseButtonGroupItem from '@/components/BaseButtonGroupItem';
import BaseField from '@/components/BaseField';
import BaseSelect from '@/components/BaseSelect';
import BaseTextarea from '@/components/BaseTextarea';
import ChatMessages from '@/components/ChatMessages';
import KeyboardKey from '@/components/KeyboardKey';
import { GlassButtonGroup } from '@/components/liquid-glass';
import type { AgentModel, Message } from '@/types/models';

/** What the chat is about: the step on the screen, or the whole review. */
export type Chat = 'step' | 'review';

interface Props {
    chat: Chat;
    onChatChange: (chat: Chat) => void;
    /** Tells one conversation from another, so each keeps its own draft and place. */
    subject: string;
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

const chats = [
    { value: 'step' as const, label: 'Passo', key: '/' },
    { value: 'review' as const, label: 'Revisão', key: 'g' },
];

/** How close to the end counts as reading the end, in pixels. */
const END_MARGIN = 80;

/** The column of the AI: the step's explanation and chat, or the chat about the whole review. */
export default function AiColumn({
    chat,
    onChatChange,
    subject,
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

    async function send(): Promise<void> {
        if (!canSend) {
            return;
        }

        followsEnd.current = true;

        if (await onAsk(draft)) {
            setDraft('');
        }
    }

    function onKeyDown(event: KeyboardEvent<HTMLTextAreaElement>): void {
        if (event.key === 'Escape') {
            event.preventDefault();
            event.currentTarget.blur();
        } else if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
            event.preventDefault();
            void send();
        }
    }

    return (
        // In a short or zoomed window the parts don't fit together: the messages keep a readable height and the column
        // itself scrolls, instead of cutting them and the question off...
        <section aria-label="IA" className="flex min-h-0 min-w-0 flex-1 flex-col overflow-x-hidden overflow-y-auto">
            <div className="flex shrink-0 flex-col gap-4 border-b border-border p-4">
                <GlassButtonGroup className="w-full bg-raised text-fg" aria-label="Assunto da conversa com a IA">
                    {chats.map(({ value, label, key }) => (
                        <BaseButtonGroupItem
                            key={value}
                            aria-pressed={chat === value}
                            className={cx(
                                'flex-1 justify-center gap-2',
                                chat === value && 'rounded-full bg-fill-strong',
                            )}
                            onClick={() => onChatChange(value)}
                        >
                            {label}
                            <KeyboardKey>{key}</KeyboardKey>
                        </BaseButtonGroupItem>
                    ))}
                </GlassButtonGroup>

                {canAsk && (
                    <BaseField label="Modelo da IA">
                        {(control) => (
                            <BaseSelect
                                {...control}
                                value={models.find((candidate) => candidate.id === model)?.label ?? ''}
                                onChange={(label) => {
                                    const picked = models.find((candidate) => candidate.label === label);

                                    if (picked) {
                                        onModelChange(picked.id);
                                    }
                                }}
                                options={models.map((candidate) => candidate.label)}
                                placeholder="Escolha um modelo"
                                searchable={false}
                            />
                        )}
                    </BaseField>
                )}
            </div>

            <div
                ref={scroller}
                className="relative flex min-h-48 flex-1 flex-col gap-6 overflow-y-auto p-4"
                onScroll={({ currentTarget: element }) => {
                    followsEnd.current = element.scrollHeight - element.scrollTop - element.clientHeight < END_MARGIN;
                }}
            >
                {chat === 'step' && children}

                {(chat === 'review' || messages.length > 0) && (
                    <section aria-labelledby="chat-title" className="flex flex-col gap-4">
                        <h2 id="chat-title" className="font-semibold text-fg">
                            {chat === 'step' ? 'Conversa sobre o passo' : 'Conversa sobre a revisão'}
                        </h2>
                        {messages.length > 0 ? (
                            <ChatMessages messages={messages} models={models} />
                        ) : (
                            <p className="text-fg-muted">
                                Pergunte sobre a mudança inteira: a IA conhece o roteiro, lê o código e pode rodar
                                comandos, como os testes, mas não edita nada.
                            </p>
                        )}
                    </section>
                )}
            </div>

            <form
                // Clipped, as the glass of its button is drawn past its edges and would leave the column a little to scroll...
                className="flex shrink-0 flex-col gap-2 overflow-clip border-t border-border p-4"
                onSubmit={(event) => {
                    event.preventDefault();
                    void send();
                }}
            >
                {canAsk ? (
                    <>
                        <BaseTextarea
                            ref={composer}
                            aria-label={chat === 'step' ? 'Pergunta sobre o passo' : 'Pergunta sobre a revisão'}
                            value={draft}
                            onChange={setDraft}
                            onKeyDown={onKeyDown}
                            rows={3}
                            className="max-h-[40dvh]"
                            maxLength={10000}
                            placeholder={
                                chat === 'step' ? 'Pergunte sobre este passo' : 'Pergunte sobre a revisão inteira'
                            }
                        />
                        <div className="flex items-center justify-between gap-2">
                            <span className="flex items-center gap-1.5 text-fg-muted">
                                <KeyboardKey>Enter</KeyboardKey> envia
                            </span>
                            <BaseButton
                                type="submit"
                                variant="primary"
                                size="sm"
                                icon={<ArrowUp />}
                                disabled={!canSend}
                                title={isAnswering ? 'A IA ainda está respondendo' : undefined}
                            >
                                Perguntar
                            </BaseButton>
                        </div>
                    </>
                ) : (
                    <p className="text-fg-muted">Só dá para perguntar enquanto a rodada está em revisão.</p>
                )}
            </form>
        </section>
    );
}
