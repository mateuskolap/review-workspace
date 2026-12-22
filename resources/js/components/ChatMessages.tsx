import { ChevronRight, CircleAlert, CircleX, FileText, LoaderCircle, Search, Terminal, Wrench } from 'lucide-react';

import { cx } from '@/classes';
import Markdown from '@/components/Markdown';
import type { AgentModel, Message, ToolUse } from '@/types/models';

interface Props {
    messages: Message[];
    models: AgentModel[];
}

/** A conversation with the AI: the reviewer's questions and the answers, with what the AI did to reach each one. */
export default function ChatMessages({ messages, models }: Props) {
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
                        <Answer
                            message={message}
                            model={models.find((candidate) => candidate.id === message.model)?.label ?? message.model}
                        />
                    )}
                </li>
            ))}
        </ol>
    );
}

function Answer({ message, model }: { message: Message; model: string | null }) {
    const isGenerating = message.status === 'generating';
    const isRunningTool = message.events.some((event) => event.status === 'running');

    return (
        <article className="flex min-w-0 flex-col gap-3" aria-busy={isGenerating}>
            <span className="sr-only">Resposta da IA:</span>

            {segments(message).map((segment, index) =>
                typeof segment === 'string' ? (
                    <Markdown key={`text-${index}`} text={segment} />
                ) : (
                    <Tool key={segment.id} event={segment} isAnswering={isGenerating} />
                ),
            )}

            {isGenerating && !isRunningTool && (
                <p className="flex items-center gap-2 text-fg-muted">
                    <LoaderCircle className="animate-spin text-accent motion-reduce:animate-none" aria-hidden="true" />
                    {message.content || message.events.length ? 'Escrevendo…' : 'Pensando…'}
                </p>
            )}

            {message.status === 'failed' && (
                <div role="alert" className="flex gap-3 rounded-card bg-fill px-4 py-3">
                    <CircleAlert className="mt-0.5 shrink-0 text-danger" aria-hidden="true" />
                    <div className="flex min-w-0 flex-1 flex-col gap-1">
                        <p className="font-medium text-fg">A IA não terminou a resposta</p>
                        {message.error && (
                            <p className="break-words whitespace-pre-wrap text-fg-muted">{message.error}</p>
                        )}
                    </div>
                </div>
            )}

            {message.status === 'ready' && model && <p className="text-sm text-fg-subtle">Respondida com {model}</p>}
        </article>
    );
}

/** The answer's text cut where the AI stopped to do something, with what it did in between. */
function segments(message: Message): (string | ToolUse)[] {
    const parts: (string | ToolUse)[] = [];
    let written = 0;

    for (const event of message.events) {
        parts.push(message.content.slice(written, event.position), event);
        written = event.position;
    }

    parts.push(message.content.slice(written));

    return parts.filter((part) => typeof part !== 'string' || part.trim() !== '');
}

const tools = {
    command: { icon: Terminal, running: 'Rodando', done: 'Rodou' },
    read: { icon: FileText, running: 'Lendo', done: 'Leu' },
    search: { icon: Search, running: 'Buscando', done: 'Buscou' },
    other: { icon: Wrench, running: 'Usando', done: 'Usou' },
};

/** One thing the AI did, such as “Rodou `cargo test`”; what a command printed is one click away. */
function Tool({ event, isAnswering }: { event: ToolUse; isAnswering: boolean }) {
    const isRunning = event.status === 'running' && isAnswering;
    const isFailed = event.status === 'failed';
    const tool = tools[event.kind];
    const Icon = isRunning ? LoaderCircle : isFailed ? CircleX : tool.icon;

    const summary = (
        <>
            <Icon
                className={cx(
                    'mt-0.5 shrink-0',
                    isRunning && 'animate-spin text-accent motion-reduce:animate-none',
                    isFailed && 'text-danger',
                )}
                aria-hidden="true"
            />
            <span className="line-clamp-3 min-w-0 flex-1 break-words group-open:line-clamp-none" title={event.detail}>
                {isRunning ? tool.running : tool.done}{' '}
                <code className="font-mono text-code break-all text-fg">{event.detail}</code>
                {isFailed && <span className="text-danger"> (falhou)</span>}
            </span>
        </>
    );

    if (!event.output) {
        return <p className="flex gap-2 text-fg-muted">{summary}</p>;
    }

    return (
        <details className="group text-fg-muted">
            <summary
                className="flex cursor-pointer list-none gap-2 rounded-md hover:text-fg [&::-webkit-details-marker]:hidden"
                title="Ver a saída"
            >
                {summary}
                <ChevronRight
                    className="mt-0.5 shrink-0 transition-transform group-open:rotate-90"
                    aria-hidden="true"
                />
            </summary>
            <pre className="mt-2 max-h-72 overflow-auto rounded-card bg-fill px-4 py-3 font-mono text-code text-fg">
                {event.output}
            </pre>
        </details>
    );
}
