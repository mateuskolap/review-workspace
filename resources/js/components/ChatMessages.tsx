import AgentAnswer from '@/components/AgentAnswer';
import type { AgentModel, Message } from '@/types/models';

interface Props {
    messages: Message[];
    models: AgentModel[];
}

/** A conversation with the AI: the reviewer's questions and the answers, with what the AI did to reach each one. */
export default function ChatMessages({ messages, models }: Props) {
    const labelOf = (id: string) => models.find((candidate) => candidate.id === id)?.label ?? id;

    return (
        <ol className="flex flex-col gap-5">
            {messages.map((message) => (
                <li key={message.id} className="flex min-w-0 flex-col">
                    {message.role === 'user' ? (
                        <div className="max-w-[90%] self-end rounded-card bg-fill-strong px-4 py-2.5">
                            <span className="sr-only">Você perguntou:</span>
                            <p className="break-words whitespace-pre-wrap text-fg">{message.content}</p>
                        </div>
                    ) : (
                        <AgentAnswer
                            content={message.content}
                            events={message.events}
                            status={message.status}
                            error={message.error}
                            failure="A IA não terminou a resposta"
                            signature={message.model && `Respondida com ${labelOf(message.model)}`}
                        />
                    )}
                </li>
            ))}
        </ol>
    );
}
