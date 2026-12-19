import { Head, Link, router } from '@inertiajs/react';
import { FolderGit2, GitBranch, GitPullRequestCreateArrow, Pencil, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

import BaseButton from '@/components/BaseButton';
import EmptyState from '@/components/EmptyState';
import { GroupedList, GroupedListItem, rowClasses } from '@/components/GroupedList';
import IconTile from '@/components/IconTile';
import Pill from '@/components/Pill';
import { GlassButtonGroup } from '@/components/liquid-glass';
import BaseButtonGroupItem from '@/components/BaseButtonGroupItem';
import {
    GlassDialog,
    GlassDialogClose,
    GlassDialogContent,
    GlassDialogDescription,
    GlassDialogFooter,
    GlassDialogTitle,
} from '@/components/liquid-glass/glass-dialog';
import PageHeader from '@/components/PageHeader';
import RepositoryDialog from '@/components/RepositoryDialog';
import type { Repository } from '@/types/models';

interface Props {
    repositories: Repository[];
}

export default function Index({ repositories }: Props) {
    const [removing, setRemoving] = useState<Repository | null>(null);
    const [isRemoveOpen, setRemoveOpen] = useState(false);
    // Kept after the dialog closes, so its title doesn't change while it fades out.
    const [editing, setEditing] = useState<Repository | null>(null);
    const [isFormOpen, setFormOpen] = useState(false);

    function openForm(repository: Repository | null): void {
        setEditing(repository);
        setFormOpen(true);
    }

    function confirmRemoval(repository: Repository): void {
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
                    <GroupedList>
                        {repositories.map((repository) => (
                            <GroupedListItem key={repository.id} inset="icon" className={rowClasses}>
                                <IconTile icon={FolderGit2} />
                                <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                                    <span className="truncate font-medium text-fg">{repository.name}</span>
                                    <span className="truncate font-mono text-sm text-fg-muted" title={repository.path}>
                                        {repository.path}
                                    </span>
                                </div>
                                <Pill className="hidden font-mono font-normal sm:inline-flex" title="Branch padrão">
                                    <GitBranch aria-hidden="true" />
                                    {repository.default_branch}
                                </Pill>
                                <GlassButtonGroup
                                    size="sm"
                                    className="shrink-0 bg-raised text-fg-muted"
                                    aria-label={`Ações de ${repository.name}`}
                                >
                                    <BaseButtonGroupItem asChild>
                                        <Link
                                            href={`/reviews/create?repository=${repository.id}`}
                                            aria-label={`Nova revisão em ${repository.name}`}
                                            title="Nova revisão"
                                        >
                                            <GitPullRequestCreateArrow />
                                        </Link>
                                    </BaseButtonGroupItem>
                                    <BaseButtonGroupItem
                                        aria-label={`Editar ${repository.name}`}
                                        title="Editar"
                                        onClick={() => openForm(repository)}
                                    >
                                        <Pencil />
                                    </BaseButtonGroupItem>
                                    <BaseButtonGroupItem
                                        aria-label={`Remover ${repository.name}`}
                                        title="Remover"
                                        onClick={() => confirmRemoval(repository)}
                                    >
                                        <Trash2 />
                                    </BaseButtonGroupItem>
                                </GlassButtonGroup>
                            </GroupedListItem>
                        ))}
                    </GroupedList>
                )}

                <RepositoryDialog open={isFormOpen} onOpenChange={setFormOpen} repository={editing} />

                <GlassDialog alert open={isRemoveOpen} onOpenChange={(open) => setRemoveOpen(open)}>
                    <GlassDialogContent>
                        <GlassDialogTitle>Remover “{removing?.name}”?</GlassDialogTitle>
                        <GlassDialogDescription>
                            O repositório sai do painel, sem alterar nem apagar nenhum arquivo em{' '}
                            <code className="font-mono break-all">{removing?.path}</code>.
                            {!!removing?.reviews_count &&
                                (removing.reviews_count === 1
                                    ? ' A revisão dele também é removida do painel.'
                                    : ` As ${removing.reviews_count} revisões dele também são removidas do painel.`)}
                        </GlassDialogDescription>
                        <GlassDialogFooter>
                            <GlassDialogClose>Cancelar</GlassDialogClose>
                            <GlassDialogClose variant="solid" action={remove}>
                                Remover
                            </GlassDialogClose>
                        </GlassDialogFooter>
                    </GlassDialogContent>
                </GlassDialog>
            </div>
        </>
    );
}
