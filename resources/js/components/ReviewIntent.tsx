import { ChevronRight } from 'lucide-react';
import { type ReactNode, useState } from 'react';

import { cx } from '@/classes';
import { GroupedList, GroupedListItem } from '@/components/GroupedList';
import Markdown from '@/components/Markdown';
import Pill from '@/components/Pill';
import ReviewAdherence from '@/components/ReviewAdherence';
import { formatDateTime } from '@/format';
import { plural } from '@/steps';
import type { Adherence, AgentModel, Intent, Review, ReviewRound, Step } from '@/types/models';

interface Props {
    review: Review;
    round: ReviewRound;
    steps: Step[];
    intent: Intent | null;
    adherence: Adherence | null;
    models: AgentModel[];
}

/** How long a request may be before it is cut, in characters. */
const LONG_REQUEST = 400;

/** What was asked for in the agent's session, and how the change compares to it. */
export default function ReviewIntent({ review, round, steps, intent, adherence, models }: Props) {
    return (
        <section className="flex flex-col gap-4" aria-labelledby="review-intent">
            <div className="flex flex-col gap-1">
                <h2 id="review-intent" className="text-lg font-semibold text-fg">
                    Intenção
                </h2>
                <p className="text-fg-muted">
                    {intent
                        ? `Importada da sessão do Claude Code: ${review.session_match_reason}.`
                        : 'Esta revisão foi aberta sem a sessão do agente, então não há o que foi pedido a ele.'}
                </p>
            </div>

            {intent && (
                <>
                    <Fold title={plural(intent.requests.length, 'pedido', 'pedidos')}>
                        <GroupedList as="ol">
                            {intent.requests.map((request) => (
                                <GroupedListItem key={request.sent_at} className="px-4 py-3">
                                    <Request text={request.text} sentAt={request.sent_at} />
                                </GroupedListItem>
                            ))}
                        </GroupedList>
                        {intent.left_out > 0 && (
                            <p className="mt-2 text-sm text-fg-subtle">
                                {intent.left_out === 1
                                    ? '1 pedido da sessão não é sobre esta branch e ficou de fora.'
                                    : `${intent.left_out} pedidos da sessão não são sobre esta branch e ficaram de fora.`}
                            </p>
                        )}
                    </Fold>

                    {intent.plan && (
                        <Fold title="Plano do agente">
                            <div className="rounded-card bg-fill px-5 py-4">
                                <Markdown text={intent.plan} />
                            </div>
                        </Fold>
                    )}

                    {intent.skills.length > 0 && (
                        <div className="flex flex-wrap items-center gap-2">
                            <h3 className="mr-1 text-fg-muted">Skills carregadas pelo agente</h3>
                            {intent.skills.map((skill) => (
                                <Pill key={skill} className="font-mono">
                                    {skill}
                                </Pill>
                            ))}
                        </div>
                    )}

                    {/* A later round has only the corrections, which say nothing about the whole of what was asked... */}
                    {round.number === 1 && (
                        <ReviewAdherence
                            reviewId={review.id}
                            round={round}
                            steps={steps}
                            adherence={adherence}
                            models={models}
                        />
                    )}
                </>
            )}
        </section>
    );
}

/** Closed until the reviewer opens it, so what was asked never pushes the script down the page. */
function Fold({ title, children }: { title: string; children: ReactNode }) {
    return (
        <details className="group">
            <summary className="flex w-fit cursor-pointer list-none items-center gap-2 rounded-sm [&::-webkit-details-marker]:hidden">
                <ChevronRight
                    className="shrink-0 text-fg-muted transition-transform group-open:rotate-90"
                    aria-hidden="true"
                />
                <h3 className="font-medium text-fg">{title}</h3>
            </summary>
            <div className="mt-3">{children}</div>
        </details>
    );
}

function Request({ text, sentAt }: { text: string; sentAt: string }) {
    const [isWhole, setWhole] = useState(false);
    const isLong = text.length > LONG_REQUEST || text.split('\n').length > 6;

    return (
        <div className="flex flex-col items-start gap-1">
            <time dateTime={sentAt} className="text-sm text-fg-subtle">
                {formatDateTime(sentAt)}
            </time>
            <p className={cx('w-full break-words whitespace-pre-wrap text-fg', isLong && !isWhole && 'line-clamp-4')}>
                {text}
            </p>
            {isLong && (
                <button
                    type="button"
                    aria-expanded={isWhole}
                    className="cursor-pointer rounded-sm text-sm text-accent hover:underline"
                    onClick={() => setWhole(!isWhole)}
                >
                    {isWhole ? 'Mostrar menos' : 'Mostrar tudo'}
                </button>
            )}
        </div>
    );
}
