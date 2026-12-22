import { ArrowUp, ListChecks, LoaderCircle, SquareCode } from 'lucide-react';
import type { KeyboardEvent, RefObject } from 'react';

import type { Chat } from '@/components/AiColumn';
import BaseButton from '@/components/BaseButton';
import ComposerSelect from '@/components/ComposerSelect';
import type { AgentModel } from '@/types/models';

interface Props {
    chat: Chat;
    onChatChange: (chat: Chat) => void;
    models: AgentModel[];
    model: string;
    onModelChange: (model: string) => void;
    draft: string;
    onDraftChange: (draft: string) => void;
    /** Questions are asked only while the round is open. */
    canAsk: boolean;
    canSend: boolean;
    isAnswering: boolean;
    onSend: () => void;
    field: RefObject<HTMLTextAreaElement | null>;
}

const chats = [
    {
        value: 'step' as const,
        label: 'Passo',
        icon: SquareCode,
        description: 'Conversa sobre o passo na tela',
        shortcut: '/',
    },
    {
        value: 'review' as const,
        label: 'Revisão',
        icon: ListChecks,
        description: 'Conversa sobre a mudança inteira',
        shortcut: 'g',
    },
];

/** Where the reviewer writes to the AI: one box with the question, what it is about, the model that answers, and send. */
export default function ChatComposer({
    chat,
    onChatChange,
    models,
    model,
    onModelChange,
    draft,
    onDraftChange,
    canAsk,
    canSend,
    isAnswering,
    onSend,
    field,
}: Props) {
    const focusField = () => field.current?.focus();

    function onKeyDown(event: KeyboardEvent<HTMLTextAreaElement>): void {
        if (event.key === 'Escape') {
            event.preventDefault();
            event.currentTarget.blur();
        } else if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
            event.preventDefault();
            onSend();
        }
    }

    return (
        <form
            // Clipped, as the glass of its button is drawn past its edges and would leave the column a little to scroll...
            className="shrink-0 overflow-clip p-3"
            onSubmit={(event) => {
                event.preventDefault();
                onSend();
            }}
        >
            <div className="control flex flex-col rounded-card has-[textarea:focus-visible]:border-accent">
                {canAsk ? (
                    <textarea
                        ref={field}
                        aria-label={chat === 'step' ? 'Pergunta sobre o passo' : 'Pergunta sobre a revisão'}
                        value={draft}
                        onChange={(event) => onDraftChange(event.target.value)}
                        onKeyDown={onKeyDown}
                        rows={2}
                        maxLength={10000}
                        placeholder={chat === 'step' ? 'Pergunte sobre este passo…' : 'Pergunte sobre a revisão…'}
                        // It grows with the question, up to a part of the window...
                        className="field-sizing-content max-h-[40dvh] min-h-16 w-full resize-none bg-transparent px-4 pt-3 pb-1 text-fg outline-none placeholder:text-fg-subtle"
                    />
                ) : (
                    <p className="px-4 pt-3 pb-1 text-fg-muted">
                        Só dá para perguntar enquanto a rodada está em revisão.
                    </p>
                )}

                <div className="flex items-center gap-0.5 p-2">
                    <ComposerSelect
                        label="Assunto da conversa"
                        options={chats}
                        value={chat}
                        onChange={onChatChange}
                        onPicked={focusField}
                    />
                    {canAsk && (
                        <>
                            <ComposerSelect
                                label="Modelo da IA"
                                options={models.map(({ id, label }) => ({ value: id, label }))}
                                value={model}
                                onChange={onModelChange}
                                onPicked={focusField}
                            />
                            <BaseButton
                                type="submit"
                                variant="primary"
                                size="sm"
                                icon={
                                    isAnswering ? (
                                        <LoaderCircle className="animate-spin motion-reduce:animate-none" />
                                    ) : (
                                        <ArrowUp />
                                    )
                                }
                                className="ml-auto"
                                disabled={!canSend}
                                aria-label="Enviar a pergunta"
                                title={
                                    isAnswering
                                        ? 'A IA ainda está respondendo'
                                        : 'Enviar (Enter); Shift+Enter quebra a linha'
                                }
                            />
                        </>
                    )}
                </div>
            </div>
        </form>
    );
}
