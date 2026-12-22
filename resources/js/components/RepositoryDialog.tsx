import { useForm, useHttp } from '@inertiajs/react';
import { FolderOpen } from 'lucide-react';
import { useEffect, useId, useState } from 'react';

import { cx } from '@/classes';
import BaseButton from '@/components/BaseButton';
import BaseField from '@/components/BaseField';
import BaseInput from '@/components/BaseInput';
import BaseModal, { BaseModalClose } from '@/components/BaseModal';
import BaseSelect from '@/components/BaseSelect';
import { toast } from '@/components/liquid-glass/glass-toast';
import Spinner from '@/components/Spinner';
import type { Repository } from '@/types/models';

interface Inspection {
    path: string;
    name: string;
    default_branch: string | null;
    branches: string[];
}

const limits = [
    { name: 'max_steps', label: 'Passos', placeholder: 'Ex.: 40' },
    { name: 'max_minutes', label: 'Minutos', placeholder: 'Ex.: 60' },
] as const;

interface Props {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    /** The repository being edited; without it, the dialog registers a new one. */
    repository?: Repository | null;
}

/**
 * Registers or edits a repository in a dialog over the page it was opened from. The path is read on blur to suggest the
 * name and to list the branches; when editing, it is read as the dialog opens, so the branch list is ready.
 */
export default function RepositoryDialog({ open, onOpenChange, repository = null }: Props) {
    const formId = useId();

    // The limits stay as text while they are typed...
    const form = useForm({ path: '', name: '', default_branch: '', max_steps: '', max_minutes: '' });
    const errors = form.errors as Partial<Record<string, string>>;
    const inspection = useHttp<{ path: string; repository: number | null }, Inspection>({
        path: '',
        repository: null,
    });

    const picker = useHttp<{ path: string }, { path: string | null }>({ path: '' });

    const [branches, setBranches] = useState<string[]>([]);
    const [inspectedPath, setInspectedPath] = useState('');
    const [suggestedName, setSuggestedName] = useState<string | null>(null);

    const pathError = form.errors.path ?? inspection.errors.path ?? picker.errors.path;
    const pathHint = picker.processing
        ? 'Escolha a pasta na janela do explorador de arquivos…'
        : inspection.processing
          ? 'Lendo o repositório…'
          : 'O caminho absoluto da raiz do repositório git. Digite ou escolha a pasta no explorador.';
    const branchPlaceholder = inspection.processing
        ? 'Lendo as branches…'
        : branches.length === 0
          ? 'Informe o caminho para listar as branches'
          : 'Escolha uma branch';

    // Each opening starts from the repository as it is, or from an empty form.
    useEffect(() => {
        if (!open) {
            return;
        }

        form.setData({
            path: repository?.path ?? '',
            name: repository?.name ?? '',
            default_branch: repository?.default_branch ?? '',
            max_steps: String(repository?.settings.max_steps ?? ''),
            max_minutes: String(repository?.settings.max_minutes ?? ''),
        });
        form.clearErrors();
        inspection.clearErrors();
        picker.clearErrors();
        setBranches([]);
        setInspectedPath('');
        setSuggestedName(null);

        if (repository) {
            void inspect(repository.path);
        }
        // oxlint-disable-next-line react-hooks/exhaustive-deps -- resets only when the dialog opens
    }, [open, repository]);

    /** Reads the repository at the path and fills in the suggestions, without overwriting a name the reviewer typed. */
    async function inspect(path: string): Promise<void> {
        setInspectedPath(path);
        form.clearErrors('path');
        inspection.cancel();
        inspection.clearErrors();
        // The repository being edited may keep its own path, so the inspection leaves it out of the duplicate check.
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

    /** Opens the system's folder dialog, which starts at the path already typed, and reads the folder it returns. */
    async function browse(): Promise<void> {
        picker.clearErrors();
        picker.transform(() => ({ path: form.data.path.trim() }));

        const result = await picker.post('/folder-picker').catch(() => undefined);

        if (!result?.path) {
            return;
        }

        form.setData('path', result.path);
        void inspect(result.path);
    }

    function inspectTypedPath(): void {
        const path = form.data.path.trim();

        if (path !== '' && path !== inspectedPath) {
            void inspect(path);
        }
    }

    function submit(): void {
        const options = {
            preserveScroll: true,
            onSuccess: () => {
                onOpenChange(false);
                toast.success(repository ? 'Alterações salvas.' : 'Repositório cadastrado.');
            },
        };

        form.transform(({ max_steps, max_minutes, ...data }) => ({
            ...data,
            ...(repository && { settings: { max_steps: Number(max_steps), max_minutes: Number(max_minutes) } }),
        }));

        if (repository) {
            form.put(`/repositories/${repository.id}`, options);
        } else {
            form.post('/repositories', options);
        }
    }

    return (
        <BaseModal
            open={open}
            onOpenChange={onOpenChange}
            scrollable={false}
            title={repository ? `Editar ${repository.name}` : 'Cadastrar repositório'}
            description={
                repository
                    ? 'Se a pasta mudou de lugar, informe o novo caminho.'
                    : 'Informe a pasta de um repositório git local. O nome e a branch padrão são sugeridos a partir dela.'
            }
            footer={
                <>
                    <BaseModalClose>Cancelar</BaseModalClose>
                    <BaseModalClose variant="primary" type="submit" {...{ form: formId }} loading={form.processing}>
                        {repository ? 'Salvar' : 'Cadastrar'}
                    </BaseModalClose>
                </>
            }
        >
            <form
                id={formId}
                className="flex flex-col gap-5 py-1"
                noValidate
                onSubmit={(event) => {
                    event.preventDefault();
                    submit();
                }}
            >
                <BaseField label="Caminho" hint={pathHint} error={pathError}>
                    {(control) => (
                        <div className="flex items-center gap-2">
                            <BaseInput
                                {...control}
                                // oxlint-disable-next-line jsx-a11y/no-autofocus -- registering starts with the path
                                autoFocus={!repository}
                                value={form.data.path}
                                onChange={(path) => form.setData('path', path)}
                                onBlur={inspectTypedPath}
                                name="path"
                                className="min-w-0 flex-1"
                                inputClassName="font-mono text-code"
                                end={inspection.processing ? <Spinner className="text-accent" /> : undefined}
                                placeholder="/home/você/projetos/meu-app"
                                autoComplete="off"
                                spellCheck="false"
                            />
                            <BaseButton
                                icon={<FolderOpen aria-hidden="true" />}
                                aria-label="Escolher a pasta no explorador de arquivos"
                                title="Escolher a pasta no explorador de arquivos"
                                loading={picker.processing}
                                onClick={() => void browse()}
                            />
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
                            loading={inspection.processing}
                            disabled={branches.length === 0}
                            options={branches}
                            placeholder={branchPlaceholder}
                            searchPlaceholder="Buscar branch…"
                            renderOption={(option) => <span className="font-mono text-code">{option}</span>}
                        />
                    )}
                </BaseField>

                {repository && (
                    <fieldset className="flex flex-col gap-1.5">
                        <legend className="mb-1.5 text-sm font-medium text-fg">Limites de uma rodada</legend>
                        <div className="grid grid-cols-2 gap-3">
                            {limits.map(({ name, label, placeholder }) => (
                                <BaseField key={name} label={label} error={errors[`settings.${name}`]}>
                                    {(control) => (
                                        <BaseInput
                                            {...control}
                                            value={form.data[name]}
                                            onChange={(value) => form.setData(name, value.replace(/\D/g, ''))}
                                            name={name}
                                            inputMode="numeric"
                                            maxLength={4}
                                            placeholder={placeholder}
                                            autoComplete="off"
                                        />
                                    )}
                                </BaseField>
                            ))}
                        </div>
                        <p className="text-sm text-fg-subtle">
                            Acima de qualquer um dos dois, o painel propõe dividir a rodada em partes.
                        </p>
                    </fieldset>
                )}
            </form>
        </BaseModal>
    );
}
