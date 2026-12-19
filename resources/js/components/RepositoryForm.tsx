import { useForm, useHttp } from '@inertiajs/react';
import { LoaderCircle } from 'lucide-react';
import { useState } from 'react';

import { cx } from '@/classes';
import BaseButton from '@/components/BaseButton';
import BaseField from '@/components/BaseField';
import BaseInput from '@/components/BaseInput';
import BaseSelect from '@/components/BaseSelect';
import type { Repository } from '@/types/models';

interface Inspection {
    path: string;
    name: string;
    default_branch: string | null;
    branches: string[];
}

interface Props {
    /** The repository being edited; without it, the form registers a new one. */
    repository?: Repository;
    branches?: string[];
}

export default function RepositoryForm({ repository, branches: initialBranches = [] }: Props) {
    const form = useForm({
        path: repository?.path ?? '',
        name: repository?.name ?? '',
        default_branch: repository?.default_branch ?? '',
    });

    const inspection = useHttp<{ path: string; repository: number | null }, Inspection>({
        path: '',
        repository: null,
    });

    const [branches, setBranches] = useState(initialBranches);
    const [inspectedPath, setInspectedPath] = useState(repository?.path ?? '');
    const [suggestedName, setSuggestedName] = useState<string | null>(null);

    const pathError = form.errors.path ?? inspection.errors.path;
    const pathHint = inspection.processing ? 'Lendo o repositório…' : 'O caminho absoluto da raiz do repositório git.';
    const branchPlaceholder =
        branches.length === 0 ? 'Informe o caminho para listar as branches' : 'Escolha uma branch';

    /** Reads the repository at the typed path and fills in the suggestions, without overwriting a name the reviewer typed. */
    async function inspect(): Promise<void> {
        const path = form.data.path.trim();

        if (path === '' || path === inspectedPath) {
            return;
        }

        setInspectedPath(path);
        form.clearErrors('path');
        inspection.cancel();
        inspection.clearErrors();
        // The repository being edited may keep its own path, so the inspection leaves it out of the duplicate check...
        inspection.transform(() => ({ path, repository: repository?.id ?? null }));

        const result = await inspection.get('/repository-inspection').catch(() => undefined);

        if (!result) {
            setBranches([]);

            return;
        }

        setBranches(result.branches);
        setSuggestedName(result.name);
        form.setData((data) => ({
            ...data,
            name: data.name === '' || data.name === suggestedName ? result.name : data.name,
            default_branch: result.branches.includes(data.default_branch)
                ? data.default_branch
                : (result.default_branch ?? ''),
        }));
    }

    function submit(): void {
        if (repository) {
            form.put(`/repositories/${repository.id}`);
        } else {
            form.post('/repositories');
        }
    }

    return (
        <form
            className="flex flex-col gap-6"
            noValidate
            onSubmit={(event) => {
                event.preventDefault();
                submit();
            }}
        >
            <BaseField label="Caminho" hint={pathHint} error={pathError}>
                {(control) => (
                    <div className="relative">
                        <BaseInput
                            {...control}
                            // oxlint-disable-next-line jsx-a11y/no-autofocus -- registering starts with the path
                            autoFocus={!repository}
                            value={form.data.path}
                            onChange={(path) => form.setData('path', path)}
                            onBlur={inspect}
                            name="path"
                            className={cx('font-mono text-code', inspection.processing && 'pr-9')}
                            placeholder="/home/você/projetos/meu-app"
                            autoComplete="off"
                            spellCheck="false"
                        />
                        {inspection.processing && (
                            <LoaderCircle
                                className="absolute top-1/2 right-3 -translate-y-1/2 animate-spin text-fg-subtle"
                                aria-hidden="true"
                            />
                        )}
                    </div>
                )}
            </BaseField>

            <BaseField
                label="Nome"
                hint="Como o repositório aparece no painel. Sugerido a partir do nome da pasta."
                error={form.errors.name}
            >
                {(control) => (
                    <BaseInput
                        {...control}
                        value={form.data.name}
                        onChange={(name) => form.setData('name', name)}
                        name="name"
                        placeholder="Ex.: meu-app"
                        autoComplete="off"
                    />
                )}
            </BaseField>

            <BaseField
                label="Branch padrão"
                hint="A branch base sugerida ao abrir uma revisão. Sugerida pelo origin/HEAD, ou main/master."
                error={form.errors.default_branch}
            >
                {(control) => (
                    <BaseSelect
                        {...control}
                        value={form.data.default_branch}
                        onChange={(branch) => form.setData('default_branch', branch)}
                        name="default_branch"
                        className={cx(form.data.default_branch !== '' && 'font-mono text-code')}
                        disabled={branches.length === 0}
                        options={branches}
                        placeholder={branchPlaceholder}
                        searchPlaceholder="Buscar branch…"
                        renderOption={(option) => <span className="font-mono text-code">{option}</span>}
                    />
                )}
            </BaseField>

            <div className="flex items-center gap-2 border-t border-border pt-6">
                <BaseButton type="submit" variant="primary" disabled={form.processing}>
                    {repository ? 'Salvar alterações' : 'Cadastrar'}
                </BaseButton>
                <BaseButton href="/repositories" variant="ghost">
                    Cancelar
                </BaseButton>
            </div>
        </form>
    );
}
