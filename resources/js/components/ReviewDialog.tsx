import { useForm, useHttp } from '@inertiajs/react';
import { FileDiff, FolderGit2, GitBranch, Plus } from 'lucide-react';
import { useEffect, useId, useRef, useState } from 'react';

import { cx } from '@/classes';
import BaseButton from '@/components/BaseButton';
import BaseField from '@/components/BaseField';
import BaseInput from '@/components/BaseInput';
import BaseModal, { BaseModalClose } from '@/components/BaseModal';
import BaseSelect from '@/components/BaseSelect';
import EmptyState from '@/components/EmptyState';
import PatchField, { noPatch, type PatchText } from '@/components/PatchField';
import RepositoryDialog from '@/components/RepositoryDialog';
import SegmentedControl from '@/components/SegmentedControl';
import { formatDateTime } from '@/format';
import { rememberedModel, rememberModel } from '@/hooks/useAiModel';
import { plural } from '@/steps';
import type { AgentModel, AgentSession, Repository, SourceType } from '@/types/models';

interface Offer {
    repositories: Repository[];
    repository_id: number | null;
    branches: string[];
    current_branch: string | null;
    readable: boolean;
    /** The models that can explain the steps, the agent's default first. */
    models: AgentModel[];
}

interface Sessions {
    sessions: AgentSession[];
    /** The session that most likely made the change, when one is likely enough. */
    suggested: string | null;
}

/** What the server reads in a patch before its review opens. */
interface PatchSummary extends Sessions {
    /** The first line of the commit's message; none when the patch has no commit. */
    subject: string | null;
    files: string[];
}

type Source = Exclude<SourceType, 'github_pr'>;

const sources = [
    { value: 'branches' as const, label: 'Branches', icon: GitBranch },
    { value: 'patch' as const, label: 'Arquivo .patch', icon: FileDiff },
];

/** How long a pasted patch rests before it is read, as it may still be being written. */
const readDelay = 300;

interface Props {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    /** The repository to start from; without it, the first one. */
    repositoryId: number | null;
}

/** Suggests the repository's default branch as the base, and the checked-out branch as the one under review. */
function suggestedBranches({ repositories, repository_id, branches, current_branch }: Offer) {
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

const noSession = 'Sem sessão';

/** Sessions may share a title, as when the same request was sent twice: those get their date, and then their id. */
function labelSessions(sessions: AgentSession[]): Map<string, AgentSession> {
    const labels = new Map<string, AgentSession>();

    for (const session of sessions) {
        const isShared = sessions.some((other) => other.id !== session.id && other.title === session.title);
        const label = isShared ? `${session.title} (${formatDateTime(session.ended_at)})` : session.title;

        labels.set(labels.has(label) || label === noSession ? `${label} ${session.id}` : label, session);
    }

    return labels;
}

/** Opens a review in a dialog over any page. The repositories and the branches are read as it opens. */
export default function ReviewDialog({ open, onOpenChange, repositoryId }: Props) {
    const formId = useId();

    const form = useForm<{
        repository_id: number | null;
        source_type: Source;
        base: string;
        head: string;
        patch: string;
        name: string;
        session_id: string | null;
        model: string | null;
    }>({
        repository_id: null,
        source_type: 'branches',
        base: '',
        head: '',
        patch: '',
        name: '',
        session_id: null,
        model: null,
    });
    const reading = useHttp<{ repository: number | null }, Offer>({ repository: null });

    const searching = useHttp<{ repository: number | null; base: string; head: string }, Sessions>({
        repository: null,
        base: '',
        head: '',
    });

    const inspecting = useHttp<{ repository_id: number | null; patch: string }, PatchSummary>({
        repository_id: null,
        patch: '',
    });

    const [patch, setPatch] = useState<PatchText>(noPatch);
    const [summary, setSummary] = useState<PatchSummary | null>(null);
    // The name the panel suggested; another one is the reviewer's, and stays...
    const suggestedName = useRef('');
    const [found, setFound] = useState<Sessions | null>(null);
    const [offer, setOffer] = useState<Offer | null>(null);
    const [hasFailed, setFailed] = useState(false);
    const [isRegistering, setRegistering] = useState(false);
    const headSelect = useRef<HTMLButtonElement>(null);

    const { repositories = [], branches = [], readable = true, models = [] } = offer ?? {};
    const model = models.find((candidate) => candidate.id === form.data.model);
    const repository = repositories.find((candidate) => candidate.id === form.data.repository_id);
    const labels = labelRepositories(repositories);
    const repositoryLabel = [...labels].find(([, candidate]) => candidate.id === repository?.id)?.[0] ?? '';
    const hasNoRepository = offer !== null && repositories.length === 0;

    const repositoryError =
        form.errors.repository_id ??
        (hasFailed
            ? 'Não foi possível carregar os repositórios e as branches. Feche e abra de novo para tentar outra vez.'
            : !readable && !reading.processing && repository
              ? `Não foi possível ler o repositório em ${repository.path}. Confira se a pasta ainda existe ou edite o caminho em Repositórios.`
              : undefined);

    const areBranchesDisabled = !readable || reading.processing || branches.length === 0;

    const branchPlaceholder = reading.processing
        ? 'Lendo as branches…'
        : offer && readable && branches.length === 0
          ? 'Nenhuma branch encontrada'
          : 'Escolha uma branch';

    // Each opening reads the branches again, as the agent may have created one since the last time.
    useEffect(() => {
        if (!open) {
            return;
        }

        setOffer(null);
        setPatch(noPatch);
        suggestedName.current = '';
        form.setData({
            repository_id: repositoryId,
            source_type: 'branches',
            base: '',
            head: '',
            patch: '',
            name: '',
            session_id: null,
            model: null,
        });
        void read(repositoryId);
        // oxlint-disable-next-line react-hooks/exhaustive-deps -- starts over only when the dialog opens
    }, [open, repositoryId]);

    // The branch under review is what is left to check once the suggestions are in.
    const isPatch = form.data.source_type === 'patch';
    const isReady = open && offer !== null && !areBranchesDisabled && !isPatch;

    useEffect(() => {
        if (isReady) {
            headSelect.current?.focus();
        }
    }, [isReady]);

    // Each pair of branches is a different change, made in a session of its own.
    const { repository_id: chosenId, base, head } = form.data;
    const canSearch =
        open && !isPatch && !areBranchesDisabled && chosenId !== null && base !== '' && head !== '' && base !== head;

    useEffect(() => {
        setFound(null);
        form.setData('session_id', null);
        searching.cancel();

        if (canSearch) {
            void search();
        }
        // oxlint-disable-next-line react-hooks/exhaustive-deps -- searches again only when the change is another
    }, [canSearch, chosenId, base, head]);

    // A patch says what it changes, and the server which sessions of the repository touched that.
    const canInspect = open && isPatch && !reading.processing && chosenId !== null && patch.text.trim() !== '';

    useEffect(() => {
        setSummary(null);
        inspecting.cancel();
        inspecting.clearErrors();

        if (isPatch) {
            setFound(null);
            form.setData('session_id', null);
        }

        if (!canInspect) {
            return;
        }

        const waiting = setTimeout(() => void inspect(), patch.fileName === null ? readDelay : 0);

        return () => clearTimeout(waiting);
        // oxlint-disable-next-line react-hooks/exhaustive-deps -- reads again only when the change is another
    }, [canInspect, chosenId, patch]);

    async function inspect(): Promise<void> {
        inspecting.transform(() => ({ repository_id: chosenId, patch: patch.text }));

        const result = await inspecting.post('/review-form/patch', { onCancel: () => {} }).catch(() => undefined);

        if (!result) {
            return;
        }

        const name = (result.subject ?? patch.fileName?.replace(/\.(patch|diff|txt)$/i, '') ?? '').slice(0, 255);

        setSummary(result);
        setFound(result);
        form.setData((current) => ({
            ...current,
            session_id: result.suggested,
            name: current.name === '' || current.name === suggestedName.current ? name : current.name,
        }));
        suggestedName.current = name;
    }

    function pickSource(source: Source): void {
        form.clearErrors();
        form.setData('source_type', source);
    }

    async function search(): Promise<void> {
        searching.transform(() => ({ repository: chosenId, base, head }));

        const result = await searching.get('/review-form/sessions', { onCancel: () => {} }).catch(() => undefined);

        if (result) {
            setFound(result);
            form.setData('session_id', result.suggested);
        }
    }

    const sessionLabels = labelSessions(found?.sessions ?? []);
    const session = found?.sessions.find((candidate) => candidate.id === form.data.session_id);
    const sessionLabel = [...sessionLabels].find(([, candidate]) => candidate === session)?.[0] ?? noSession;
    const isSearching = isPatch ? canInspect && inspecting.processing : canSearch && searching.processing;

    const sessionHint = !found
        ? 'A sessão do Claude Code em que a mudança foi feita traz o que foi pedido ao agente.'
        : session
          ? `${session.id === found.suggested ? 'Sugerida' : 'Escolhida'}: ${session.reason}.`
          : found.sessions.length === 0
            ? 'Nenhuma sessão do Claude Code foi encontrada para esta mudança.'
            : 'Sem a sessão, a revisão não mostra o que foi pedido ao agente.';

    /** Reads what the form offers for a repository, and fills in the suggested branches. */
    async function read(id: number | null): Promise<void> {
        setFailed(false);
        form.clearErrors();
        reading.cancel();
        reading.transform(() => ({ repository: id }));

        const result = await reading.get('/review-form', { onCancel: () => {} }).catch(() => undefined);

        if (!result) {
            return;
        }

        setOffer(result);
        form.setData((current) => ({
            ...current,
            repository_id: result.repository_id,
            ...suggestedBranches(result),
            session_id: null,
            model: current.model ?? rememberedModel(result.models),
        }));
    }

    function choose(label: string): void {
        const chosen = labels.get(label);

        if (!chosen || chosen.id === form.data.repository_id) {
            return;
        }

        form.setData({ ...form.data, repository_id: chosen.id, base: '', head: '', session_id: null });
        void read(chosen.id);
    }

    const branchOption = (option: string) => <span className="font-mono text-code">{option}</span>;

    return (
        <>
            <BaseModal
                open={open}
                onOpenChange={onOpenChange}
                width="lg"
                title="Nova revisão"
                description={
                    isPatch
                        ? 'A revisão usa só o que o patch mostra. O repositório dá as convenções do projeto e a sessão do agente.'
                        : 'A revisão cobre o que a branch de origem mudou desde que saiu da base, só com o que está commitado.'
                }
                footer={
                    <>
                        <BaseModalClose>Cancelar</BaseModalClose>
                        {!hasNoRepository && (
                            <BaseModalClose
                                variant="primary"
                                type="submit"
                                {...{ form: formId }}
                                loading={form.processing}
                                disabled={isSearching || (isPatch ? !readable || !summary : areBranchesDisabled)}
                            >
                                {form.processing ? 'Abrindo…' : 'Abrir revisão'}
                            </BaseModalClose>
                        )}
                    </>
                }
            >
                {hasNoRepository ? (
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
                        id={formId}
                        className="flex flex-col gap-5 py-1"
                        noValidate
                        onSubmit={(event) => {
                            event.preventDefault();

                            if (form.data.model) {
                                rememberModel(form.data.model);
                            }

                            form.transform(({ base, head, name, ...data }) =>
                                isPatch ? { ...data, name, patch: patch.text } : { ...data, base, head },
                            );
                            form.post('/reviews', { onSuccess: () => onOpenChange(false) });
                        }}
                    >
                        <BaseField label="Repositório" hint={repository?.path} error={repositoryError}>
                            {(control) => (
                                <BaseSelect
                                    {...control}
                                    value={repositoryLabel}
                                    onChange={choose}
                                    options={[...labels.keys()]}
                                    loading={!offer && !hasFailed}
                                    placeholder={offer || hasFailed ? 'Escolha um repositório' : 'Carregando…'}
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

                        <SegmentedControl
                            name="source_type"
                            label="Origem da mudança"
                            options={sources}
                            value={form.data.source_type}
                            onChange={pickSource}
                        />

                        {isPatch ? (
                            <>
                                <PatchField
                                    label="Patch"
                                    hint="Do git format-patch, do git diff ou do diff -u."
                                    error={form.errors.patch ?? inspecting.errors.patch}
                                    value={patch}
                                    onChange={(value) => {
                                        form.clearErrors('patch');
                                        setPatch(value);
                                    }}
                                    summary={
                                        summary
                                            ? `Muda ${plural(summary.files.length, 'arquivo', 'arquivos')}.`
                                            : undefined
                                    }
                                    isReading={isSearching}
                                />

                                <BaseField
                                    label="Nome"
                                    hint="Como a revisão aparece no painel."
                                    error={form.errors.name}
                                >
                                    {(control) => (
                                        <BaseInput
                                            {...control}
                                            value={form.data.name}
                                            onChange={(name) => form.setData('name', name)}
                                            maxLength={255}
                                            placeholder="Ex.: Carrinho com desconto"
                                        />
                                    )}
                                </BaseField>
                            </>
                        ) : (
                            <div className="grid grid-cols-2 gap-5">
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
                                            loading={reading.processing}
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
                                            loading={reading.processing}
                                            disabled={areBranchesDisabled}
                                            options={branches}
                                            placeholder={branchPlaceholder}
                                            searchPlaceholder="Buscar branch…"
                                            renderOption={branchOption}
                                        />
                                    )}
                                </BaseField>
                            </div>
                        )}

                        <BaseField label="Sessão do agente" hint={sessionHint} error={form.errors.session_id}>
                            {(control) => (
                                <BaseSelect
                                    {...control}
                                    value={found && !isSearching ? sessionLabel : ''}
                                    onChange={(label) =>
                                        form.setData('session_id', sessionLabels.get(label)?.id ?? null)
                                    }
                                    loading={isSearching}
                                    disabled={!found || found.sessions.length === 0}
                                    options={[noSession, ...sessionLabels.keys()]}
                                    placeholder={
                                        isSearching
                                            ? 'Procurando a sessão…'
                                            : isPatch
                                              ? 'Escolha o patch primeiro'
                                              : 'Escolha as branches primeiro'
                                    }
                                    searchPlaceholder="Buscar sessão…"
                                    renderOption={(option) => {
                                        const candidate = sessionLabels.get(option);

                                        return candidate ? (
                                            <span className="flex min-w-0 flex-col">
                                                <span className="truncate">{candidate.title}</span>
                                                <span className="truncate text-sm text-fg-subtle">
                                                    {formatDateTime(candidate.ended_at)} · {candidate.reason}
                                                </span>
                                            </span>
                                        ) : (
                                            option
                                        );
                                    }}
                                />
                            )}
                        </BaseField>

                        <BaseField
                            label="Modelo da IA"
                            hint="Com uma sessão do agente, compara a mudança com o pedido assim que a revisão abre. Nos passos, a IA só trabalha quando você pede."
                            error={form.errors.model}
                        >
                            {(control) => (
                                <BaseSelect
                                    {...control}
                                    value={model?.label ?? ''}
                                    onChange={(label) =>
                                        form.setData(
                                            'model',
                                            models.find((candidate) => candidate.label === label)?.id ?? null,
                                        )
                                    }
                                    options={models.map((candidate) => candidate.label)}
                                    loading={!offer && !hasFailed}
                                    placeholder={offer || hasFailed ? 'Escolha um modelo' : 'Carregando…'}
                                    searchable={false}
                                />
                            )}
                        </BaseField>
                    </form>
                )}
            </BaseModal>

            <RepositoryDialog
                open={isRegistering}
                onOpenChange={(next) => {
                    setRegistering(next);

                    if (!next) {
                        void read(null);
                    }
                }}
            />
        </>
    );
}
