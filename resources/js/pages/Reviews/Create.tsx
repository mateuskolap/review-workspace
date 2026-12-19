import { Head, router, useForm } from '@inertiajs/react';
import { FolderGit2, LoaderCircle, Plus } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { cx } from '@/classes';
import BaseButton from '@/components/BaseButton';
import BaseField from '@/components/BaseField';
import BaseSelect from '@/components/BaseSelect';
import EmptyState from '@/components/EmptyState';
import PageHeader from '@/components/PageHeader';
import RepositoryDialog from '@/components/RepositoryDialog';
import { usePreviousPage } from '@/hooks/usePreviousPage';
import type { Repository } from '@/types/models';

interface Props {
    repositories: Repository[];
    repository_id: number | null;
    branches: string[];
    current_branch: string | null;
    readable: boolean;
}

/** Suggests the repository's default branch as the base, and the checked-out branch as the one under review. */
function suggestedBranches({ repositories, repository_id, branches, current_branch }: Props) {
    const defaultBranch = repositories.find((candidate) => candidate.id === repository_id)?.default_branch ?? '';
    const base = branches.includes(defaultBranch) ? defaultBranch : '';
    const head = current_branch && branches.includes(current_branch) && current_branch !== base ? current_branch : '';

    return { base, head };
}

/** The select works with labels, and two repositories may share a name: those get their path to tell them apart. */
function labelRepositories(repositories: Repository[]): Map<string, Repository> {
    return new Map(
        repositories.map((candidate) => {
            const isShared = repositories.some((other) => other.id !== candidate.id && other.name === candidate.name);

            return [isShared ? `${candidate.name} (${candidate.path})` : candidate.name, candidate];
        }),
    );
}

export default function Create(props: Props) {
    const { repositories, repository_id, branches, readable } = props;

    const form = useForm({ repository_id, ...suggestedBranches(props) });

    // Cancel goes back to the page the visitor came from, such as the repository list...
    const back = usePreviousPage('/reviews');

    const [isLoadingBranches, setLoadingBranches] = useState(false);
    const [isRegistering, setRegistering] = useState(false);
    const headSelect = useRef<HTMLButtonElement>(null);

    const repository = repositories.find((candidate) => candidate.id === repository_id);
    const labels = labelRepositories(repositories);
    const repositoryLabel = [...labels].find(([, candidate]) => candidate.id === form.data.repository_id)?.[0] ?? '';

    const repositoryError =
        form.errors.repository_id ??
        (!readable && repository
            ? `Não foi possível ler o repositório em ${repository.path}. Confira se a pasta ainda existe ou edite o caminho em Repositórios.`
            : undefined);

    const areBranchesDisabled = !readable || isLoadingBranches || branches.length === 0;

    const branchPlaceholder = isLoadingBranches
        ? 'Lendo as branches…'
        : readable && branches.length === 0
          ? 'Nenhuma branch encontrada'
          : 'Escolha uma branch';

    // A new repository brings its own branches, and the suggestions follow them...
    const loadedRepository = useRef(repository_id);

    useEffect(() => {
        if (loadedRepository.current === repository_id) {
            return;
        }

        loadedRepository.current = repository_id;
        form.setData({ repository_id, ...suggestedBranches(props) });
        form.clearErrors();
        // The suggestions follow the repository the server answered with, not every change of the form.
        // oxlint-disable-next-line react-hooks/exhaustive-deps
    }, [repository_id, branches]);

    useEffect(() => {
        if (!areBranchesDisabled) {
            headSelect.current?.focus();
        }
        // Only the first render picks the field to start from.
        // oxlint-disable-next-line react-hooks/exhaustive-deps
    }, []);

    function choose(label: string): void {
        const chosen = labels.get(label);

        if (!chosen || chosen.id === form.data.repository_id) {
            return;
        }

        form.setData('repository_id', chosen.id);

        router.get(
            '/reviews/create',
            { repository: chosen.id },
            {
                only: ['repository_id', 'branches', 'current_branch', 'readable'],
                preserveState: true,
                preserveScroll: true,
                replace: true,
                onStart: () => setLoadingBranches(true),
                onFinish: () => setLoadingBranches(false),
            },
        );
    }

    const branchOption = (option: string) => <span className="font-mono text-code">{option}</span>;

    return (
        <>
            <Head title="Nova revisão" />

            <PageHeader
                title="Nova revisão"
                description="Escolha o repositório e as branches. A revisão cobre o que a branch de origem mudou desde que saiu da base, só com o que está commitado."
            />

            <div className="mx-auto w-full max-w-5xl px-8 py-8">
                {repositories.length === 0 ? (
                    <EmptyState
                        icon={FolderGit2}
                        title="Nenhum repositório cadastrado"
                        description="Cadastre a pasta de um repositório git local para abrir uma revisão das mudanças feitas nele."
                    >
                        <BaseButton variant="primary" icon={<Plus />} onClick={() => setRegistering(true)}>
                            Cadastrar repositório
                        </BaseButton>
                    </EmptyState>
                ) : (
                    <form
                        className="flex max-w-2xl flex-col gap-6"
                        noValidate
                        onSubmit={(event) => {
                            event.preventDefault();
                            form.post('/reviews');
                        }}
                    >
                        <BaseField label="Repositório" hint={repository?.path} error={repositoryError}>
                            {(control) => (
                                <BaseSelect
                                    {...control}
                                    value={repositoryLabel}
                                    onChange={choose}
                                    options={[...labels.keys()]}
                                    placeholder="Escolha um repositório"
                                    searchPlaceholder="Buscar repositório…"
                                    renderOption={(option) => (
                                        <span className="flex min-w-0 items-baseline gap-2">
                                            <span className="truncate">{labels.get(option)?.name}</span>
                                            <span className="truncate font-mono text-sm text-fg-subtle">
                                                {labels.get(option)?.path}
                                            </span>
                                        </span>
                                    )}
                                />
                            )}
                        </BaseField>

                        <BaseField
                            label="Branch base"
                            hint="O ponto de comparação. Sugerida a partir da branch padrão do repositório."
                            error={form.errors.base}
                        >
                            {(control) => (
                                <BaseSelect
                                    {...control}
                                    value={form.data.base}
                                    onChange={(base) => form.setData('base', base)}
                                    className={cx(form.data.base !== '' && 'font-mono text-code')}
                                    disabled={areBranchesDisabled}
                                    options={branches}
                                    placeholder={branchPlaceholder}
                                    searchPlaceholder="Buscar branch…"
                                    renderOption={branchOption}
                                />
                            )}
                        </BaseField>

                        <BaseField
                            label="Branch de origem"
                            hint="A branch com as mudanças a revisar, em geral a branch em que o agente trabalhou."
                            error={form.errors.head}
                        >
                            {(control) => (
                                <BaseSelect
                                    {...control}
                                    ref={headSelect}
                                    value={form.data.head}
                                    onChange={(head) => form.setData('head', head)}
                                    className={cx(form.data.head !== '' && 'font-mono text-code')}
                                    disabled={areBranchesDisabled}
                                    options={branches}
                                    placeholder={branchPlaceholder}
                                    searchPlaceholder="Buscar branch…"
                                    renderOption={branchOption}
                                />
                            )}
                        </BaseField>

                        <div className="flex items-center gap-2 border-t border-border pt-6">
                            <BaseButton
                                type="submit"
                                variant="primary"
                                disabled={form.processing || areBranchesDisabled}

                                icon={
                                    form.processing ? (
                                        <LoaderCircle className="animate-spin" aria-hidden="true" />
                                    ) : undefined
                                }
                            >
                                {form.processing ? 'Abrindo…' : 'Abrir revisão'}
                            </BaseButton>
                            <BaseButton href={back} variant="ghost">
                                Cancelar
                            </BaseButton>
                        </div>
                    </form>
                )}
            </div>

            {/* Outside the empty state, which leaves once the first repository is registered: the dialog closes itself. */}
            <RepositoryDialog open={isRegistering} onOpenChange={setRegistering} />
        </>
    );
}
