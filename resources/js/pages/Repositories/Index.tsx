import { Head, router } from '@inertiajs/react';
import { FolderGit2, GitBranch, GitPullRequestCreateArrow, Pencil, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

import BaseButton from '@/components/BaseButton';
import BaseModal from '@/components/BaseModal';
import EmptyState from '@/components/EmptyState';
import PageHeader from '@/components/PageHeader';
import type { Repository } from '@/types/models';

interface Props {
    repositories: Repository[];
}

export default function Index({ repositories }: Props) {
    const [removing, setRemoving] = useState<Repository | null>(null);
    const [isRemoveOpen, setRemoveOpen] = useState(false);
    const [isRemoveProcessing, setRemoveProcessing] = useState(false);

    function confirmRemoval(repository: Repository): void {
        setRemoving(repository);
        setRemoveOpen(true);
    }

    function remove(): void {
        if (!removing) {
            return;
        }

        router.delete(`/repositories/${removing.id}`, {
            preserveScroll: true,
            onStart: () => setRemoveProcessing(true),
            onSuccess: () => setRemoveOpen(false),
            onFinish: () => setRemoveProcessing(false),
        });
    }

    const createButton = (
        <BaseButton href="/repositories/create" variant="primary">
            <Plus />
            Cadastrar repositório
        </BaseButton>
    );

    return (
        <>
            <Head title="Repositórios" />

            <PageHeader
                title="Repositórios"
                description="Os repositórios git locais cujas mudanças você revisa."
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
                    <ul className="divide-y divide-border overflow-hidden rounded-xl border border-border bg-raised">
                        {repositories.map((repository) => (
                            <li key={repository.id} className="flex items-center gap-4 px-5 py-4">
                                <span className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-selected text-fg-muted">
                                    <FolderGit2 className="size-4.5" />
                                </span>
                                <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                                    <span className="truncate font-medium text-fg">{repository.name}</span>
                                    <span className="truncate font-mono text-sm text-fg-muted" title={repository.path}>
                                        {repository.path}
                                    </span>
                                </div>
                                <span
                                    className="hidden shrink-0 items-center gap-1.5 rounded-md border border-border px-2 py-0.5 font-mono text-sm text-fg-muted sm:flex"
                                    title="Branch padrão"
                                >
                                    <GitBranch className="size-3.5 text-fg-subtle" />
                                    {repository.default_branch}
                                </span>
                                <div className="flex shrink-0 items-center gap-1">
                                    <BaseButton
                                        href={`/reviews/create?repository=${repository.id}`}
                                        variant="ghost"
                                        size="icon"
                                        aria-label={`Nova revisão em ${repository.name}`}
                                        title="Nova revisão"
                                    >
                                        <GitPullRequestCreateArrow />
                                    </BaseButton>
                                    <BaseButton
                                        href={`/repositories/${repository.id}/edit`}
                                        variant="ghost"
                                        size="icon"
                                        aria-label={`Editar ${repository.name}`}
                                        title="Editar"
                                    >
                                        <Pencil />
                                    </BaseButton>
                                    <BaseButton
                                        variant="ghost"
                                        size="icon"
                                        aria-label={`Remover ${repository.name}`}
                                        title="Remover"
                                        onClick={() => confirmRemoval(repository)}
                                    >
                                        <Trash2 />
                                    </BaseButton>
                                </div>
                            </li>
                        ))}
                    </ul>
                )}

                <BaseModal open={isRemoveOpen} onOpenChange={setRemoveOpen} title="Remover repositório">
                    {removing && (
                        <div className="flex flex-col gap-6">
                            <div className="flex flex-col gap-2">
                                <p className="text-fg-muted">
                                    <span className="font-medium text-fg">{removing.name}</span> sai do painel. Nenhum
                                    arquivo em{' '}
                                    <code className="font-mono text-code break-all text-fg">{removing.path}</code> é
                                    alterado ou apagado.
                                </p>
                                {!!removing.reviews_count && (
                                    <p className="text-fg-muted">
                                        {removing.reviews_count === 1
                                            ? 'A revisão dele também é removida do painel.'
                                            : `As ${removing.reviews_count} revisões dele também são removidas do painel.`}
                                    </p>
                                )}
                            </div>
                            <div className="flex justify-end gap-2">
                                <BaseButton variant="ghost" onClick={() => setRemoveOpen(false)}>
                                    Cancelar
                                </BaseButton>
                                <BaseButton variant="danger" disabled={isRemoveProcessing} onClick={remove}>
                                    Remover
                                </BaseButton>
                            </div>
                        </div>
                    )}
                </BaseModal>
            </div>
        </>
    );
}
