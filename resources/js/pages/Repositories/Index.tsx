import { Head, Link, router } from '@inertiajs/react';
import {
    Clock,
    FolderGit2,
    GitBranch,
    GitPullRequestCreateArrow,
    ListChecks,
    ListTodo,
    Pencil,
    Plus,
    Trash2,
    TriangleAlert,
} from 'lucide-react';
import { useState } from 'react';

import { cx } from '@/classes';
import BaseButton from '@/components/BaseButton';
import BaseButtonGroup, { BaseButtonGroupItem } from '@/components/BaseButtonGroup';
import BaseModal, { BaseModalClose } from '@/components/BaseModal';
import EmptyState from '@/components/EmptyState';
import { pressable, stretchedLink } from '@/components/GroupedList';
import IconTile from '@/components/IconTile';
import Pill from '@/components/Pill';
import PageHeader from '@/components/PageHeader';
import ProgressBar from '@/components/ProgressBar';
import RepositoryDialog from '@/components/RepositoryDialog';
import Spinner from '@/components/Spinner';
import { formatDateTime, formatElapsed, formatMinutes } from '@/format';
import { useReloadWhile } from '@/hooks/useReloadWhile';
import { useReviewDialog } from '@/hooks/useReviewDialog';
import { useShortcuts } from '@/hooks/useShortcuts';
import { plural } from '@/steps';
import type { RepositoryOverview } from '@/types/models';

interface Props {
    /** The ones with the latest activity first. */
    repositories: RepositoryOverview[];
}

/** The home page: the repositories, with how far the reviews of each are. */
export default function Index({ repositories }: Props) {
    const openReviewDialog = useReviewDialog();
    const [removing, setRemoving] = useState<RepositoryOverview | null>(null);
    const [isRemoveOpen, setRemoveOpen] = useState(false);
    // Kept after the dialog closes, so its title doesn't change while it fades out.
    const [editing, setEditing] = useState<RepositoryOverview | null>(null);
    const [isFormOpen, setFormOpen] = useState(false);

    useReloadWhile(
        repositories.some((repository) => repository.analyzing > 0),
        ['repositories'],
    );
    useShortcuts([{ key: 'n', description: 'Nova revisão', handler: () => openReviewDialog() }]);

    function openForm(repository: RepositoryOverview | null): void {
        setEditing(repository);
        setFormOpen(true);
    }

    function confirmRemoval(repository: RepositoryOverview): void {
        setRemoving(repository);
        setRemoveOpen(true);
    }

    /** Resolves once the server answers, so the dialog's button stays pending until then. */
    function remove(): Promise<void> {
        return new Promise((resolve, reject) => {
            if (!removing) {
                resolve();

                return;
            }

            router.delete(`/repositories/${removing.id}`, {
                preserveScroll: true,
                onSuccess: () => resolve(),
                onError: () => reject(new Error('remove failed')),
                onCancel: () => reject(new Error('remove canceled')),
            });
        });
    }

    const reviewsRemoved = removing ? removing.open + removing.completed : 0;

    const createButton = (
        <BaseButton variant="primary" icon={<Plus />} onClick={() => openForm(null)}>
            Cadastrar repositório
        </BaseButton>
    );

    return (
        <>
            <Head title="Repositórios" />

            <PageHeader
                title="Repositórios"
                description="Escolha um repositório para ver as revisões dele ou abrir outra."
                meta={<Totals repositories={repositories} />}
                actions={repositories.length > 0 && createButton}
            />

            <div className="mx-auto w-full max-w-5xl px-8 py-8">
                {repositories.length === 0 ? (
                    <EmptyState
                        icon={FolderGit2}
                        title="Nenhum repositório cadastrado"
                        description="Cadastre a pasta de um repositório git local para começar a revisar as mudanças feitas nele."
                    >
                        {createButton}
                    </EmptyState>
                ) : (
                    <ul className="grid grid-cols-[repeat(auto-fit,minmax(min(26rem,100%),1fr))] gap-3">
                        {repositories.map((repository) => (
                            <RepositoryCard
                                key={repository.id}
                                repository={repository}
                                onReview={() => openReviewDialog(repository.id)}
                                onEdit={() => openForm(repository)}
                                onRemove={() => confirmRemoval(repository)}
                            />
                        ))}
                    </ul>
                )}

                <RepositoryDialog open={isFormOpen} onOpenChange={setFormOpen} repository={editing} />

                <BaseModal
                    alert
                    open={isRemoveOpen}
                    onOpenChange={setRemoveOpen}
                    title={`Remover “${removing?.name}”?`}
                    description={
                        <>
                            O repositório sai do painel, sem alterar nem apagar nenhum arquivo em{' '}
                            <code className="font-mono break-all">{removing?.path}</code>.
                            {reviewsRemoved > 0 &&
                                (reviewsRemoved === 1
                                    ? ' A revisão dele também é removida do painel.'
                                    : ` As ${reviewsRemoved} revisões dele também são removidas do painel.`)}
                        </>
                    }
                    footer={
                        <>
                            <BaseModalClose>Cancelar</BaseModalClose>
                            <BaseModalClose variant="primary" action={remove}>
                                Remover
                            </BaseModalClose>
                        </>
                    }
                />
            </div>
        </>
    );
}

/** What is waiting for the reviewer in all the repositories; nothing when no review is open. */
function Totals({ repositories }: Props) {
    const sum = (count: (repository: RepositoryOverview) => number) =>
        repositories.reduce((total, repository) => total + count(repository), 0);
    const open = sum((repository) => repository.open);
    const pending = sum((repository) => repository.steps - repository.decided);
    const seconds = sum((repository) => repository.seconds_left);

    if (open === 0) {
        return null;
    }

    return (
        <ul className="mt-1.5 flex flex-wrap items-center gap-x-6 gap-y-2 text-fg-muted">
            <li className="flex items-center gap-2">
                <ListChecks className="shrink-0 text-fg-subtle" aria-hidden="true" />
                {plural(open, 'revisão aberta', 'revisões abertas')}
            </li>
            {pending > 0 && (
                <li className="flex items-center gap-2">
                    <ListTodo className="shrink-0 text-fg-subtle" aria-hidden="true" />
                    {plural(pending, 'passo por decidir', 'passos por decidir')}
                </li>
            )}
            {seconds > 0 && (
                <li className="flex items-center gap-2" title="Estimativa para os passos que faltam">
                    <Clock className="shrink-0 text-fg-subtle" aria-hidden="true" />
                    Cerca de {formatMinutes(Math.ceil(seconds / 60))}
                </li>
            )}
        </ul>
    );
}

interface CardProps {
    repository: RepositoryOverview;
    onReview: () => void;
    onEdit: () => void;
    onRemove: () => void;
}

function RepositoryCard({ repository, onReview, onEdit, onRemove }: CardProps) {
    return (
        <li className={cx('relative flex flex-col gap-4 rounded-card bg-fill p-5', pressable)}>
            <div className="flex items-start gap-4">
                <IconTile icon={FolderGit2} size="lg" />
                <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                    <h2 className="flex min-w-0">
                        <Link
                            href={`/repositories/${repository.id}`}
                            className={cx('truncate font-semibold text-fg after:!rounded-card', stretchedLink)}
                        >
                            {repository.name}
                        </Link>
                    </h2>
                    <span className="line-clamp-2 font-mono text-sm break-all text-fg-muted" title={repository.path}>
                        {repository.path}
                    </span>
                </div>
                <BaseButtonGroup
                    size="sm"
                    className="relative z-10 text-fg-muted"
                    aria-label={`Ações de ${repository.name}`}
                >
                    <BaseButtonGroupItem
                        aria-label={`Nova revisão em ${repository.name}`}
                        title="Nova revisão"
                        onClick={onReview}
                    >
                        <GitPullRequestCreateArrow />
                    </BaseButtonGroupItem>
                    <BaseButtonGroupItem aria-label={`Editar ${repository.name}`} title="Editar" onClick={onEdit}>
                        <Pencil />
                    </BaseButtonGroupItem>
                    <BaseButtonGroupItem aria-label={`Remover ${repository.name}`} title="Remover" onClick={onRemove}>
                        <Trash2 />
                    </BaseButtonGroupItem>
                </BaseButtonGroup>
            </div>

            <ul className="flex flex-wrap items-center gap-x-5 gap-y-1.5 text-fg-muted">
                {!repository.readable && (
                    <li className="flex items-center gap-2 text-danger">
                        <TriangleAlert className="shrink-0" aria-hidden="true" />
                        Não foi possível ler a pasta. Se ela mudou de lugar, edite o caminho.
                    </li>
                )}
                {repository.current_branch && (
                    <li className="flex min-w-0 items-center gap-2" title="Branch em uso na pasta">
                        <GitBranch className="shrink-0 text-fg-subtle" aria-hidden="true" />
                        <span className="sr-only">Branch em uso:</span>
                        <span className="truncate font-mono text-code">{repository.current_branch}</span>
                    </li>
                )}
                {repository.last_activity_at && (
                    <li
                        className="flex items-center gap-2"
                        title={`Última atividade: ${formatDateTime(repository.last_activity_at)}`}
                    >
                        <Clock className="shrink-0 text-fg-subtle" aria-hidden="true" />
                        <span className="sr-only">Última atividade:</span>
                        <time dateTime={repository.last_activity_at}>{formatElapsed(repository.last_activity_at)}</time>
                    </li>
                )}
            </ul>

            <ReviewsSummary repository={repository} />
        </li>
    );
}

/** How many reviews the repository has, how much of the open ones is decided, and what they wait for. */
function ReviewsSummary({ repository }: { repository: RepositoryOverview }) {
    const { open, completed, decided, steps, seconds_left, analyzing, to_close, batch_sent, failed } = repository;

    if (open + completed === 0) {
        return <p className="mt-auto text-fg-muted">Nenhuma revisão ainda</p>;
    }

    return (
        <div className="mt-auto flex flex-col gap-2.5">
            <p className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
                <span className={cx(open > 0 ? 'font-medium text-fg' : 'text-fg-muted')}>
                    {open > 0 ? plural(open, 'revisão aberta', 'revisões abertas') : 'Nenhuma revisão aberta'}
                </span>
                {completed > 0 && <span className="text-fg-muted">{plural(completed, 'concluída', 'concluídas')}</span>}
            </p>

            {steps > 0 && (
                <>
                    <ProgressBar label="Passos decididos nas revisões abertas" value={decided} total={steps} />
                    <p className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 text-fg-muted tabular-nums">
                        <span>
                            {decided} de {plural(steps, 'passo decidido', 'passos decididos')}
                        </span>
                        {seconds_left > 0 && (
                            <span title="Estimativa para os passos que faltam">
                                Faltam cerca de {formatMinutes(Math.ceil(seconds_left / 60))}
                            </span>
                        )}
                    </p>
                </>
            )}

            {analyzing + to_close + batch_sent + failed > 0 && (
                <ul className="flex flex-wrap gap-2" aria-label="Situação das revisões abertas">
                    {analyzing > 0 && (
                        <Pill>
                            <Spinner className="text-accent" />
                            {analyzing} em análise
                        </Pill>
                    )}
                    {to_close > 0 && <Pill tone="success">{plural(to_close, 'pronta', 'prontas')} para fechar</Pill>}
                    {batch_sent > 0 && <Pill tone="accent">{batch_sent} com lote enviado</Pill>}
                    {failed > 0 && <Pill tone="danger">{failed} com falha na análise</Pill>}
                </ul>
            )}
        </div>
    );
}
