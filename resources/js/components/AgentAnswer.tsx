import { ChevronRight, CircleAlert, CircleX, FilePen, FileText, Search, Terminal, Wrench } from 'lucide-react';

import { cx } from '@/classes';
import Markdown from '@/components/Markdown';
import Spinner from '@/components/Spinner';
import type { MessageStatus, ToolUse } from '@/types/models';

interface Props {
    content: string;
    events: ToolUse[];
    status: MessageStatus;
    error: string | null;
    /** What to say when it stopped before the end. */
    failure: string;
    /** Who answered, once it ends. */
    signature?: string | null;
}

/** What the AI wrote, as it writes it, with what it did in between. */
export default function AgentAnswer({ content, events, status, error, failure, signature }: Props) {
    const isGenerating = status === 'generating';
    const isRunningTool = events.some((event) => event.status === 'running');

    return (
        <article className="flex min-w-0 flex-col gap-3" aria-busy={isGenerating}>
            <span className="sr-only">Resposta da IA:</span>

            {segments(content, events).map((segment, index) =>
                typeof segment === 'string' ? (
                    <Markdown key={`text-${index}`} text={segment} />
                ) : (
                    <Tool key={segment.id} event={segment} isAnswering={isGenerating} />
                ),
            )}

            {isGenerating && !isRunningTool && (
                <p className="flex items-center gap-2 text-fg-muted">
                    <Spinner className="text-accent" />
                    <span className="shimmer">{content || events.length ? 'Escrevendo…' : 'Pensando…'}</span>
                </p>
            )}

            {status === 'failed' && (
                <div role="alert" className="flex gap-3 rounded-card bg-fill px-4 py-3">
                    <CircleAlert className="mt-0.5 shrink-0 text-danger" aria-hidden="true" />
                    <div className="flex min-w-0 flex-1 flex-col gap-1">
                        <p className="font-medium text-fg">{failure}</p>
                        {error && <p className="break-words whitespace-pre-wrap text-fg-muted">{error}</p>}
                    </div>
                </div>
            )}

            {status === 'ready' && signature && <p className="text-sm text-fg-subtle">{signature}</p>}
        </article>
    );
}

/** The answer's text cut where the AI stopped to do something, with what it did in between. */
function segments(content: string, events: ToolUse[]): (string | ToolUse)[] {
    const parts: (string | ToolUse)[] = [];
    let written = 0;

    for (const event of events) {
        parts.push(content.slice(written, event.position), event);
        written = event.position;
    }

    parts.push(content.slice(written));

    return parts.filter((part) => typeof part !== 'string' || part.trim() !== '');
}

const tools = {
    command: { icon: Terminal, running: 'Rodando', done: 'Rodou' },
    read: { icon: FileText, running: 'Lendo', done: 'Leu' },
    search: { icon: Search, running: 'Buscando', done: 'Buscou' },
    edit: { icon: FilePen, running: 'Editando', done: 'Editou' },
    other: { icon: Wrench, running: 'Usando', done: 'Usou' },
};

/** One thing the AI did, such as “Rodou `cargo test`”; what a command printed is one click away. */
function Tool({ event, isAnswering }: { event: ToolUse; isAnswering: boolean }) {
    const isRunning = event.status === 'running' && isAnswering;
    const isFailed = event.status === 'failed';
    const tool = tools[event.kind];
    const Icon = isFailed ? CircleX : tool.icon;

    const summary = (
        <>
            {isRunning ? (
                <Spinner className="mt-0.5 text-accent" />
            ) : (
                <Icon className={cx('mt-0.5 shrink-0', isFailed && 'text-danger')} aria-hidden="true" />
            )}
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
