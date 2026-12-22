import { Link } from '@inertiajs/react';
import { ChevronRight, FileDiff, GitBranch, MessageSquareText } from 'lucide-react';
import { type ReactNode, useId, useState } from 'react';

import { cx } from '@/classes';
import BaseButton from '@/components/BaseButton';
import { GroupedListItem, pressable, rowClasses, stretchedLink } from '@/components/GroupedList';
import IconTile from '@/components/IconTile';
import Pill from '@/components/Pill';
import { decisions } from '@/decisions';
import { formatDateTime } from '@/format';
import { requestStatuses } from '@/requests';
import { isPatchOnly, reviewTitle, roundStatuses } from '@/reviews';
import { plural } from '@/steps';
import type { Decision, HistoryChat, HistoryEntry, HistoryMatch, HistoryRound, StepPlace } from '@/types/models';

/** How many matches of a review show before the reviewer asks for the rest. */
const FEW_MATCHES = 5;

const kinds: Record<HistoryMatch['kind'], string> = {
    request: 'Pedido',
    question: 'Pergunta',
    answer: 'Resposta da IA',
};

const decisionOrder: Decision[] = ['approved', 'change_requested', 'revert_requested', 'doubt', 'pending'];

/** A review in the history: a line that sums it up, what the search found in it, and all of it a click away. */
export default function ReviewHistory({ entry }: { entry: HistoryEntry }) {
    const { review, rounds, chat, matches } = entry;
    const [isOpen, setOpen] = useState(false);
    const contentId = useId();

    const isPatch = isPatchOnly(review);
    const requests = rounds.reduce((sum, round) => sum + round.requests.length, 0);
    const chats = rounds.reduce((sum, round) => sum + round.chats.length, chat ? 1 : 0);
    const summary = [
        plural(rounds.length, 'rodada', 'rodadas'),
        requests > 0 && plural(requests, 'pedido', 'pedidos'),
        chats > 0 && plural(chats, 'conversa', 'conversas'),
    ].filter(Boolean);

    // The chat about the whole review lives beside the code, so it opens over the step where the review is...
    const chatUrl = entry.chat_step_id
        ? `/reviews/${review.id}/steps/${entry.chat_step_id}?chat=review`
        : `/reviews/${review.id}`;
    const urlOf = (step: StepPlace | null) => (step ? `/reviews/${review.id}/steps/${step.id}` : chatUrl);

    return (
        <GroupedListItem inset="icon">
            <div className={cx(rowClasses, pressable, 'relative')}>
                <IconTile icon={isPatch ? FileDiff : GitBranch} />
                <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                    <h2 className="flex min-w-0">
                        <button
                            type="button"
                            aria-expanded={isOpen}
                            aria-controls={contentId}
                            title={reviewTitle(review)}
                            className={cx(
                                'cursor-pointer truncate text-left text-fg',
                                !isPatch && 'font-mono text-code',
                                stretchedLink,
                            )}
                            onClick={() => setOpen(!isOpen)}
                        >
                            {reviewTitle(review)}
                        </button>
                    </h2>
                    <p className="truncate text-sm text-fg-muted">{summary.join(' · ')}</p>
                </div>
                <Pill tone={review.status === 'open' ? 'accent' : 'neutral'}>
                    {review.status === 'open' ? 'Aberta' : 'Concluída'}
                </Pill>
                <time
                    dateTime={review.created_at}
                    className="hidden shrink-0 text-fg-muted tabular-nums sm:block"
                    title="Quando a revisão foi criada"
                >
                    {formatDateTime(review.created_at)}
                </time>
                <ChevronRight
                    className={cx('shrink-0 text-fg-muted transition-transform', isOpen && 'rotate-90')}
                    aria-hidden="true"
                />
            </div>

            {matches.length > 0 && <Matches matches={matches} urlOf={urlOf} />}

            <div id={contentId} hidden={!isOpen} className="pr-4 pb-5 pl-4 sm:pl-[68px]">
                {isOpen && (
                    <div className="flex flex-col items-start gap-6 pt-2">
                        {rounds.map((round) => (
                            <Round key={round.id} reviewId={review.id} round={round} urlOf={urlOf} />
                        ))}
                        {chat && (
                            <Block title="Conversa sobre a revisão">
                                <Conversation chat={chat} href={chatUrl} />
                            </Block>
                        )}
                        <BaseButton size="sm" href={`/reviews/${review.id}`}>
                            Abrir a revisão
                        </BaseButton>
                    </div>
                )}
            </div>
        </GroupedListItem>
    );
}

type UrlOf = (step: StepPlace | null) => string;

/** Where the text searched for shows up in the review, each place leading to its step or chat. */
function Matches({ matches, urlOf }: { matches: HistoryMatch[]; urlOf: UrlOf }) {
    const [isWhole, setWhole] = useState(false);
    const rest = matches.length - FEW_MATCHES;

    return (
        <div className="flex flex-col items-start gap-1 pr-4 pb-3 pl-4 sm:pl-[68px]">
            <ul className="-mx-2 flex w-[calc(100%+1rem)] flex-col">
                {matches.slice(0, isWhole ? undefined : FEW_MATCHES).map((match, index) => (
                    <li key={index}>
                        <Link
                            href={urlOf(match.step)}
                            className={cx('flex flex-col gap-0.5 rounded-lg px-2 py-1.5', pressable)}
                        >
                            <span className="flex min-w-0 flex-wrap items-baseline gap-x-2 text-sm text-fg-muted">
                                <span>{kinds[match.kind]}</span>
                                {match.step ? <StepName step={match.step} /> : <span>na conversa sobre a revisão</span>}
                            </span>
                            {match.excerpt && (
                                <span className="line-clamp-2 break-words text-fg">
                                    {match.excerpt.before}
                                    <mark className="rounded-sm bg-accent-soft font-medium text-accent">
                                        {match.excerpt.found}
                                    </mark>
                                    {match.excerpt.after}
                                </span>
                            )}
                        </Link>
                    </li>
                ))}
            </ul>
            {rest > 0 && (
                <button
                    type="button"
                    aria-expanded={isWhole}
                    className="cursor-pointer rounded-sm text-sm text-accent hover:underline"
                    onClick={() => setWhole(!isWhole)}
                >
                    {isWhole ? 'Mostrar menos' : `Mostrar mais ${plural(rest, 'resultado', 'resultados')}`}
                </button>
            )}
        </div>
    );
}

function Round({ reviewId, round, urlOf }: { reviewId: number; round: HistoryRound; urlOf: UrlOf }) {
    const tally = decisionOrder.filter((decision) => round.decisions[decision]);

    return (
        <section className="flex w-full flex-col gap-3" aria-labelledby={`round-${round.id}`}>
            <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
                <h3 id={`round-${round.id}`} className="font-semibold text-fg">
                    <Link
                        href={`/reviews/${reviewId}?round=${round.number}`}
                        className="rounded-sm hover:underline"
                        title="Abrir a rodada"
                    >
                        Rodada {round.number}
                    </Link>
                </h3>
                <span className={cx('text-sm', round.status === 'failed' ? 'text-danger' : 'text-fg-muted')}>
                    {roundStatuses[round.status]}
                </span>
                <time dateTime={round.created_at} className="text-sm text-fg-muted tabular-nums">
                    {formatDateTime(round.created_at)}
                </time>
            </div>

            {tally.length > 0 && (
                <ul className="flex flex-wrap gap-x-5 gap-y-1" aria-label="Decisões">
                    {tally.map((decision) => {
                        const { icon: Icon, label, text } = decisions[decision];

                        return (
                            <li key={decision} className="flex items-center gap-1.5 text-fg-muted">
                                <Icon className={cx('shrink-0', text)} aria-hidden="true" />
                                {label}
                                <span className="font-medium text-fg tabular-nums">{round.decisions[decision]}</span>
                            </li>
                        );
                    })}
                </ul>
            )}

            {round.requests.length > 0 && (
                <Block title="Pedidos">
                    <ul className="flex flex-col gap-3">
                        {round.requests.map((request) => {
                            const { icon: Icon, label, tone } = requestStatuses[request.status];
                            // Until a later round looks at it, all there is to say is that it went to the agent...
                            const isOnlySent = request.status === 'sent' && request.evaluated_in_round_id === null;

                            return (
                                <li key={request.id} className="flex flex-col gap-1">
                                    <span className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1">
                                        <Pill tone={tone}>
                                            <Icon aria-hidden="true" />
                                            {isOnlySent ? 'Enviado' : label}
                                        </Pill>
                                        <Link href={urlOf(request.step)} className="min-w-0 rounded-sm hover:underline">
                                            <StepName step={request.step} />
                                        </Link>
                                        <span className="text-sm text-fg-subtle">
                                            {request.kind === 'change' ? 'Alteração' : 'Reversão'}
                                        </span>
                                    </span>
                                    {request.body && (
                                        <p className="border-l-2 border-separator pl-3 break-words whitespace-pre-wrap text-fg-muted">
                                            {request.body}
                                        </p>
                                    )}
                                </li>
                            );
                        })}
                    </ul>
                </Block>
            )}

            {round.chats.length > 0 && (
                <Block title="Conversas sobre os passos">
                    <ul className="flex flex-col gap-3">
                        {round.chats.map((chat) => (
                            <li key={chat.id}>
                                <Conversation chat={chat} href={urlOf(chat.step)} />
                            </li>
                        ))}
                    </ul>
                </Block>
            )}
        </section>
    );
}

function Block({ title, children }: { title: string; children: ReactNode }) {
    return (
        <div className="flex w-full flex-col gap-2">
            <h4 className="text-sm font-medium text-fg-muted">{title}</h4>
            {children}
        </div>
    );
}

function Conversation({ chat, href }: { chat: HistoryChat; href: string }) {
    return (
        <div className="flex gap-2.5">
            <MessageSquareText className="mt-1 shrink-0 text-fg-subtle" aria-hidden="true" />
            <div className="flex min-w-0 flex-col gap-0.5">
                <Link href={href} className="line-clamp-2 rounded-sm break-words text-fg hover:underline">
                    {chat.first_question}
                </Link>
                <span className="flex min-w-0 flex-wrap gap-x-2 text-sm text-fg-muted">
                    {chat.step && <StepName step={chat.step} />}
                    <span>{plural(chat.questions, 'pergunta', 'perguntas')}</span>
                    <time dateTime={chat.last_asked_at} className="tabular-nums" title="Última pergunta">
                        {formatDateTime(chat.last_asked_at)}
                    </time>
                </span>
            </div>
        </div>
    );
}

function StepName({ step }: { step: StepPlace }) {
    return (
        <span className="font-mono text-code break-all text-fg" title={`${step.file_path}: passo ${step.position}`}>
            {step.symbol_name ?? step.file_path}
        </span>
    );
}
