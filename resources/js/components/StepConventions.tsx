import { CircleCheck, TriangleAlert } from 'lucide-react';

import { cx } from '@/classes';
import Prose from '@/components/Prose';
import { conventionName } from '@/conventions';
import { plural } from '@/steps';
import type { ConventionFinding } from '@/types/models';

interface Props {
    findings: ConventionFinding[];
    /** The paths of the documents that apply to the step; null when the step was not checked. */
    applied: string[] | null;
    /** Just checked, in front of the reviewer. */
    isArriving: boolean;
    /** Opens the text of one of them. */
    onOpen: (path: string) => void;
}

/** How the step compares to the conventions of the reviewed repository: each rule it breaks, and where the rule is. */
export default function StepConventions({ findings, applied, isArriving, onOpen }: Props) {
    if (applied === null) {
        return null;
    }

    const others = applied.filter((path) => !findings.some((finding) => finding.skill_path === path));

    return (
        <section aria-labelledby="step-conventions" className={cx('flex flex-col gap-3', isArriving && 'arrive')}>
            <h2 id="step-conventions" className="font-semibold text-fg">
                Convenções
            </h2>

            {findings.length > 0 ? (
                <div
                    role="note"
                    className={cx(
                        'flex gap-3 rounded-card bg-warning-soft px-5 py-4',
                        isArriving && 'sheen [--sheen:var(--warning)]',
                    )}
                >
                    <TriangleAlert className="mt-0.5 shrink-0 text-warning" aria-hidden="true" />
                    <div className="flex min-w-0 flex-1 flex-col gap-4">
                        <p className="font-medium text-fg">
                            {plural(findings.length, 'regra descumprida', 'regras descumpridas')}
                        </p>
                        <ul className="flex flex-col gap-4">
                            {findings.map((finding) => (
                                <li key={finding.id} className="flex flex-col items-start gap-1">
                                    <DocumentLink path={finding.skill_path} onOpen={onOpen} />
                                    <div className="font-medium">
                                        <Prose text={finding.rule} />
                                    </div>
                                    <Prose text={finding.message} />
                                    {finding.skill_loaded_by_agent !== null && (
                                        <p className="text-sm text-fg-muted">
                                            {finding.skill_loaded_by_agent
                                                ? 'O agente carregou esta skill na sessão.'
                                                : 'O agente não carregou esta skill na sessão.'}
                                        </p>
                                    )}
                                </li>
                            ))}
                        </ul>
                    </div>
                </div>
            ) : (
                <p className="flex items-center gap-2 text-fg-muted">
                    <CircleCheck className="shrink-0 text-success" aria-hidden="true" />
                    Nenhuma regra descumprida.
                </p>
            )}

            {others.length > 0 && (
                <p className="flex flex-wrap items-baseline gap-x-3 gap-y-1 text-fg-muted">
                    {findings.length > 0 ? 'Também valem para o passo:' : 'Valem para o passo:'}
                    {others.map((path) => (
                        <DocumentLink key={path} path={path} onOpen={onOpen} />
                    ))}
                </p>
            )}
        </section>
    );
}

function DocumentLink({ path, onOpen }: { path: string; onOpen: (path: string) => void }) {
    return (
        <button
            type="button"
            title={`Ler ${path}`}
            className="cursor-pointer rounded-sm text-left font-mono text-code break-all text-accent hover:underline"
            onClick={() => onOpen(path)}
        >
            {conventionName(path)}
        </button>
    );
}
