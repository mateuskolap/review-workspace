import { CircleAlert, RotateCw, Sparkles } from 'lucide-react';

import BaseButton from '@/components/BaseButton';
import BaseField from '@/components/BaseField';
import BaseSelect from '@/components/BaseSelect';
import EmptyState from '@/components/EmptyState';
import KeyboardKey from '@/components/KeyboardKey';
import Pill from '@/components/Pill';
import type { AgentModel, ChangeNote, Explanation, Step } from '@/types/models';

interface Props {
    step: Step;
    explanation: Explanation | null;
    models: AgentModel[];
    /** The model the next explanation will use. */
    model: string;
    onModelChange: (model: string) => void;
    /** Explanations are asked for only while the round is open. */
    canRequest: boolean;
    requesting: boolean;
    onRequest: () => void;
}

/** The AI's explanation of the step, made only when the reviewer asks for it. */
export default function StepExplanation({
    step,
    explanation,
    models,
    model,
    onModelChange,
    canRequest,
    requesting,
    onRequest,
}: Props) {
    if (step.kind === 'generated' || step.kind === 'moved') {
        return (
            <EmptyState
                icon={Sparkles}
                title="Sem explicação da IA"
                description={
                    step.kind === 'generated'
                        ? 'Arquivos gerados não passam pela IA.'
                        : 'Símbolos que só mudaram de lugar ou de nome não passam pela IA.'
                }
            />
        );
    }

    const status = step.explanation_status;
    const labelOf = (id: string | null) => models.find((candidate) => candidate.id === id)?.label ?? id;

    return (
        <div className="flex flex-col gap-4">
            <h2 className="font-semibold text-fg">Explicação</h2>

            {canRequest && status !== 'generating' && (
                <BaseField label="Modelo da IA">
                    {(control) => (
                        <BaseSelect
                            {...control}
                            value={labelOf(model) ?? ''}
                            onChange={(label) => {
                                const picked = models.find((candidate) => candidate.label === label);

                                if (picked) {
                                    onModelChange(picked.id);
                                }
                            }}
                            options={models.map((candidate) => candidate.label)}
                            placeholder="Escolha um modelo"
                            searchPlaceholder="Buscar modelo…"
                        />
                    )}
                </BaseField>
            )}

            {status === null && (
                <EmptyState
                    icon={Sparkles}
                    title="Sem explicação"
                    description={
                        canRequest
                            ? 'Peça uma explicação quando quiser ajuda para entender este passo.'
                            : 'Explicações só podem ser pedidas enquanto a rodada está em revisão.'
                    }
                >
                    {canRequest && (
                        <BaseButton variant="primary" icon={<Sparkles />} disabled={requesting} onClick={onRequest}>
                            Explicar
                            <KeyboardKey>e</KeyboardKey>
                        </BaseButton>
                    )}
                </EmptyState>
            )}

            {status === 'generating' && (
                <EmptyState
                    icon={Sparkles}
                    title="Gerando a explicação…"
                    description="A tela se atualiza sozinha quando ela ficar pronta."
                />
            )}

            {status === 'failed' && (
                <div role="alert" className="flex flex-col gap-3 rounded-[20px] bg-fill px-5 py-4">
                    <div className="flex gap-3">
                        <CircleAlert className="mt-0.5 shrink-0 text-danger" aria-hidden="true" />
                        <div className="flex min-w-0 flex-1 flex-col gap-1">
                            <p className="font-medium text-fg">Não foi possível gerar a explicação</p>
                            {step.explanation_error && (
                                <p className="break-words whitespace-pre-wrap text-fg-muted">
                                    {step.explanation_error}
                                </p>
                            )}
                        </div>
                    </div>
                    {canRequest && (
                        <BaseButton
                            className="self-start"
                            icon={<RotateCw />}
                            disabled={requesting}
                            onClick={onRequest}
                        >
                            Tentar de novo
                        </BaseButton>
                    )}
                </div>
            )}

            {status === 'ready' && explanation && (
                <>
                    <Ready step={step} explanation={explanation} />
                    <div className="flex flex-wrap items-center justify-between gap-2 text-fg-muted">
                        {explanation.model && <span>Gerada com {labelOf(explanation.model)}</span>}
                        {canRequest && (
                            <BaseButton
                                variant="ghost"
                                size="sm"
                                icon={<RotateCw />}
                                disabled={requesting}
                                onClick={onRequest}
                            >
                                Explicar de novo
                            </BaseButton>
                        )}
                    </div>
                </>
            )}
        </div>
    );
}

function Ready({ step, explanation }: { step: Step; explanation: Explanation }) {
    return (
        <article className="flex flex-col gap-6">
            <section className="flex flex-col gap-2" aria-labelledby="explanation-summary">
                <h3 id="explanation-summary" className="font-semibold text-fg">
                    Resumo
                </h3>
                <Prose text={explanation.summary} />
            </section>

            {explanation.changes.length > 0 && (
                <section className="flex flex-col gap-3" aria-labelledby="explanation-changes">
                    <h3 id="explanation-changes" className="font-semibold text-fg">
                        O que mudou
                    </h3>
                    <ol className="flex flex-col gap-4">
                        {explanation.changes.map((note) => (
                            <li key={`${note.kind}-${note.file_path}-${note.start}`} className="flex flex-col gap-1.5">
                                <NoteHeading note={note} showFile={note.file_path !== step.file_path} />
                                {note.explanation && <Prose text={note.explanation} />}
                            </li>
                        ))}
                    </ol>
                </section>
            )}

            {explanation.impacts.length > 0 && (
                <section className="flex flex-col gap-2" aria-labelledby="explanation-impacts">
                    <h3 id="explanation-impacts" className="font-semibold text-fg">
                        Impactos
                    </h3>
                    <ul className="flex list-disc flex-col gap-1.5 pl-5 marker:text-fg-subtle">
                        {explanation.impacts.map((impact) => (
                            <li key={impact}>
                                <Prose text={impact} />
                            </li>
                        ))}
                    </ul>
                </section>
            )}
        </article>
    );
}

function NoteHeading({ note, showFile }: { note: ChangeNote; showFile: boolean }) {
    const isInsertion = note.kind === 'insertion';
    const lines = note.start === note.end ? `linha ${note.start}` : `linhas ${note.start}–${note.end}`;

    return (
        <p className="flex flex-wrap items-center gap-x-2 gap-y-1 text-fg-muted">
            <Pill tone={isInsertion ? 'success' : 'danger'}>{isInsertion ? 'Inserção' : 'Deleção'}</Pill>
            <span className="tabular-nums" title={isInsertion ? 'Na versão nova' : 'Na versão antiga'}>
                {lines}
            </span>
            {showFile && <span className="font-mono text-code break-all">{note.file_path}</span>}
        </p>
    );
}

/** The AI's plain text, with the names of code it wraps in backticks set as code. */
function Prose({ text }: { text: string }) {
    return (
        <p className="break-words whitespace-pre-wrap text-fg">
            {text.split('`').map((part, index) =>
                index % 2 === 1 ? (
                    <code key={index} className="rounded-md bg-fill-strong px-1 py-px font-mono text-code">
                        {part}
                    </code>
                ) : (
                    part
                ),
            )}
        </p>
    );
}
