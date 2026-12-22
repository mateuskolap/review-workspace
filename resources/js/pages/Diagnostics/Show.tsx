import { Head, router } from '@inertiajs/react';
import { Bot, Play } from 'lucide-react';
import { type ReactNode, useState } from 'react';

import { cx } from '@/classes';
import BaseButton from '@/components/BaseButton';
import { GroupedList, GroupedListItem, rowClasses } from '@/components/GroupedList';
import PageHeader from '@/components/PageHeader';
import Pill, { type PillTone } from '@/components/Pill';
import Working from '@/components/Working';
import { formatDateTime } from '@/format';
import { useArrival } from '@/hooks/useArrival';
import type { AgentRun, RunStatus } from '@/types/models';

interface Installation {
    agent: string;
    installed: boolean;
    version: string | null;
    minimum_version: string;
    supported: boolean;
    error: string | null;
}

interface Props {
    installation: Installation;
    max_concurrent_runs: number;
    test_run: AgentRun | null;
}

const statuses: Record<RunStatus, { label: string; tone: PillTone }> = {
    queued: { label: 'Na fila', tone: 'neutral' },
    running: { label: 'Executando', tone: 'accent' },
    succeeded: { label: 'Funcionou', tone: 'success' },
    failed: { label: 'Falhou', tone: 'danger' },
};

export default function Show({ installation, max_concurrent_runs, test_run }: Props) {
    const [isTesting, setTesting] = useState(false);
    const isArriving = useArrival(isTesting);

    function runTest(): void {
        router.post(
            '/diagnostics/test-run',
            {},
            { preserveScroll: true, onStart: () => setTesting(true), onFinish: () => setTesting(false) },
        );
    }

    return (
        <>
            <Head title="Diagnóstico" />

            <PageHeader
                title="Diagnóstico"
                description="Confira se a IA local está pronta para explicar os passos e conversar sobre as revisões."
            />

            <div className="mx-auto flex w-full max-w-5xl flex-col gap-10 px-8 py-8">
                <section className="flex flex-col gap-3" aria-labelledby="installation">
                    <h2 id="installation" className="text-lg font-semibold text-fg">
                        Instalação
                    </h2>

                    <GroupedList>
                        <Row label="Agente">
                            <span className="text-fg">{installation.agent}</span>
                            {installation.installed ? (
                                <Pill tone="success">Instalado</Pill>
                            ) : (
                                <Pill tone="danger">Não encontrado</Pill>
                            )}
                        </Row>
                        <Row label="Versão">
                            {installation.version ? (
                                <>
                                    <span className="font-mono text-fg">{installation.version}</span>
                                    {installation.supported ? (
                                        <Pill tone="success">Compatível</Pill>
                                    ) : (
                                        <Pill tone="danger">Abaixo da mínima</Pill>
                                    )}
                                </>
                            ) : (
                                <span className="text-fg-subtle">Desconhecida</span>
                            )}
                        </Row>
                        <Row label="Versão mínima">
                            <span className="font-mono text-fg-muted">{installation.minimum_version}</span>
                        </Row>
                        <Row label="Execuções simultâneas">
                            <span className="text-fg-muted">até {max_concurrent_runs}</span>
                        </Row>
                    </GroupedList>

                    {!installation.installed && (
                        <p className="text-sm text-fg-muted">
                            Instale o {installation.agent} e confira se o comando <code>claude</code> está no PATH do
                            painel, ou aponte <code>CLAUDE_BINARY</code> no <code>.env</code> para o programa.
                        </p>
                    )}
                    {installation.installed && !installation.supported && installation.version && (
                        <p className="text-sm text-fg-muted">
                            Atualize o {installation.agent} com <code>claude update</code>: o painel usa opções que
                            chegaram na versão {installation.minimum_version}.
                        </p>
                    )}
                    {installation.error && (
                        <p className="text-sm whitespace-pre-wrap text-danger">{installation.error}</p>
                    )}
                </section>

                <section className="flex flex-col gap-3" aria-labelledby="test-run">
                    <div className="flex items-end justify-between gap-6">
                        <div className="flex flex-col gap-1">
                            <h2 id="test-run" className="text-lg font-semibold text-fg">
                                Execução de teste
                            </h2>
                            <p className="max-w-prose text-fg-muted">
                                Pede ao agente uma resposta curta, só com permissão de leitura, e confere se ela volta
                                no formato pedido.
                            </p>
                        </div>
                        <BaseButton
                            variant="primary"
                            loading={isTesting}
                            disabled={!installation.installed}
                            icon={<Play />}
                            onClick={runTest}
                        >
                            {isTesting ? 'Executando…' : 'Executar teste'}
                        </BaseButton>
                    </div>

                    {isTesting ? (
                        <Working
                            card
                            icon={Bot}
                            title="Esperando o agente responder"
                            description="Pode levar alguns segundos."
                            outline={[['w-1/2', 'w-2/3', 'w-2/5']]}
                        />
                    ) : test_run ? (
                        <TestRun run={test_run} isArriving={isArriving} />
                    ) : (
                        <p className="rounded-card bg-fill px-5 py-4 text-fg-muted">Nenhum teste executado ainda.</p>
                    )}
                </section>
            </div>
        </>
    );
}

function Row({ label, children }: { label: string; children: ReactNode }) {
    return (
        <GroupedListItem>
            <div className={rowClasses}>
                <span className="w-48 shrink-0 text-fg-muted">{label}</span>
                <span className="flex min-w-0 flex-1 items-center justify-between gap-3">{children}</span>
            </div>
        </GroupedListItem>
    );
}

function TestRun({ run, isArriving }: { run: AgentRun; isArriving: boolean }) {
    const status = statuses[run.status];

    return (
        <GroupedList className={cx(isArriving && 'arrive sheen')}>
            <Row label="Resultado">
                <span className="text-fg-muted">
                    <time dateTime={run.created_at}>{formatDateTime(run.created_at)}</time>
                    {duration(run) && <> · {duration(run)}</>}
                </span>
                <Pill tone={status.tone}>{status.label}</Pill>
            </Row>
            {run.error && (
                <Row label="Erro">
                    <span className="min-w-0 whitespace-pre-wrap text-danger">{run.error}</span>
                </Row>
            )}
            {run.session_id && (
                <Row label="Sessão">
                    <span className="truncate font-mono text-sm text-fg-muted">{run.session_id}</span>
                </Row>
            )}
            <Row label="Comando">
                <code className="min-w-0 text-sm break-all text-fg-muted">{run.command}</code>
            </Row>
        </GroupedList>
    );
}

function duration(run: AgentRun): string | null {
    if (!run.started_at || !run.finished_at) {
        return null;
    }

    const seconds = (new Date(run.finished_at).getTime() - new Date(run.started_at).getTime()) / 1000;

    return `${seconds.toLocaleString('pt-BR', { maximumFractionDigits: 1 })} s`;
}
