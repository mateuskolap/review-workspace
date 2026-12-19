<script setup lang="ts">
import { Head, router, useForm } from '@inertiajs/vue3';
import { FolderGit2, LoaderCircle, Plus } from '@lucide/vue';
import { computed, onMounted, ref, watch } from 'vue';

import BaseButton from '@/components/BaseButton.vue';
import BaseField from '@/components/BaseField.vue';
import BaseSelect from '@/components/BaseSelect.vue';
import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import { usePreviousPage } from '@/composables/usePreviousPage';
import type { Repository } from '@/types/models';

const props = defineProps<{
    repositories: Repository[];
    repository_id: number | null;
    branches: string[];
    current_branch: string | null;
    readable: boolean;
}>();

const form = useForm({
    repository_id: props.repository_id,
    base: '',
    head: '',
});

// Cancel goes back to the page the visitor came from, such as the repository list...
const back = usePreviousPage('/reviews');

const isLoadingBranches = ref(false);
const headSelect = ref<InstanceType<typeof BaseSelect>>();

const repository = computed(() => props.repositories.find((candidate) => candidate.id === props.repository_id));

// The select works with labels, and two repositories may share a name: those get their path to tell them apart.
const labels = computed(
    () =>
        new Map(
            props.repositories.map((candidate) => {
                const isShared = props.repositories.some(
                    (other) => other.id !== candidate.id && other.name === candidate.name,
                );

                return [isShared ? `${candidate.name} (${candidate.path})` : candidate.name, candidate];
            }),
        ),
);

const repositoryLabel = computed({
    get: () => [...labels.value].find(([, candidate]) => candidate.id === form.repository_id)?.[0] ?? '',
    set: (label) => {
        const chosen = labels.value.get(label);

        if (chosen && chosen.id !== form.repository_id) {
            choose(chosen);
        }
    },
});

const repositoryError = computed(() => {
    if (form.errors.repository_id) {
        return form.errors.repository_id;
    }

    if (!props.readable && repository.value) {
        return `Não foi possível ler o repositório em ${repository.value.path}. Confira se a pasta ainda existe ou edite o caminho em Repositórios.`;
    }

    return undefined;
});

const areBranchesDisabled = computed(() => !props.readable || isLoadingBranches.value || props.branches.length === 0);

const branchPlaceholder = computed(() => {
    if (isLoadingBranches.value) {
        return 'Lendo as branches…';
    }

    return props.readable && props.branches.length === 0 ? 'Nenhuma branch encontrada' : 'Escolha uma branch';
});

applyDefaults();

watch(
    () => props.repository_id,
    () => {
        form.repository_id = props.repository_id;
        form.clearErrors();
        applyDefaults();
    },
);

onMounted(() => {
    if (!areBranchesDisabled.value) {
        (headSelect.value?.$el as HTMLElement | undefined)?.querySelector('button')?.focus();
    }
});

/** Suggests the repository's default branch as the base, and the checked-out branch as the one under review. */
function applyDefaults(): void {
    const defaultBranch = repository.value?.default_branch ?? '';

    form.base = props.branches.includes(defaultBranch) ? defaultBranch : '';
    form.head =
        props.current_branch && props.branches.includes(props.current_branch) && props.current_branch !== form.base
            ? props.current_branch
            : '';
}

function choose(chosen: Repository): void {
    form.repository_id = chosen.id;

    router.get(
        '/reviews/create',
        { repository: chosen.id },
        {
            only: ['repository_id', 'branches', 'current_branch', 'readable'],
            preserveState: true,
            preserveScroll: true,
            replace: true,
            onStart: () => (isLoadingBranches.value = true),
            onFinish: () => (isLoadingBranches.value = false),
        },
    );
}

function submit(): void {
    form.post('/reviews');
}
</script>

<template>
    <Head title="Nova revisão" />

    <PageHeader
        title="Nova revisão"
        description="Escolha o repositório e as branches. A revisão cobre o que a branch de origem mudou desde que saiu da base, só com o que está commitado."
    />

    <div class="mx-auto w-full max-w-5xl px-8 py-8">
        <EmptyState
            v-if="repositories.length === 0"
            :icon="FolderGit2"
            title="Nenhum repositório cadastrado"
            description="Cadastre a pasta de um repositório git local para abrir uma revisão das mudanças feitas nele."
        >
            <BaseButton href="/repositories/create" variant="primary">
                <Plus />
                Cadastrar repositório
            </BaseButton>
        </EmptyState>

        <form v-else class="flex max-w-2xl flex-col gap-6" novalidate @submit.prevent="submit">
            <BaseField
                v-slot="{ id, describedBy, invalid }"
                label="Repositório"
                :hint="repository?.path"
                :error="repositoryError"
            >
                <BaseSelect
                    :id="id"
                    v-model="repositoryLabel"
                    :options="[...labels.keys()]"
                    placeholder="Escolha um repositório"
                    search-placeholder="Buscar repositório…"
                    :aria-describedby="describedBy"
                    :aria-invalid="invalid"
                >
                    <template #option="{ option }">
                        <span class="flex min-w-0 items-baseline gap-2">
                            <span class="truncate">{{ labels.get(option)?.name }}</span>
                            <span class="truncate font-mono text-sm text-fg-subtle">{{
                                labels.get(option)?.path
                            }}</span>
                        </span>
                    </template>
                </BaseSelect>
            </BaseField>

            <BaseField
                v-slot="{ id, describedBy, invalid }"
                label="Branch base"
                hint="O ponto de comparação. Sugerida a partir da branch padrão do repositório."
                :error="form.errors.base"
            >
                <BaseSelect
                    :id="id"
                    v-model="form.base"
                    :class="{ 'font-mono text-code': form.base !== '' }"
                    :disabled="areBranchesDisabled"
                    :options="branches"
                    :placeholder="branchPlaceholder"
                    search-placeholder="Buscar branch…"
                    :aria-describedby="describedBy"
                    :aria-invalid="invalid"
                >
                    <template #option="{ option }">
                        <span class="font-mono text-code">{{ option }}</span>
                    </template>
                </BaseSelect>
            </BaseField>

            <BaseField
                v-slot="{ id, describedBy, invalid }"
                label="Branch de origem"
                hint="A branch com as mudanças a revisar, em geral a branch em que o agente trabalhou."
                :error="form.errors.head"
            >
                <BaseSelect
                    :id="id"
                    ref="headSelect"
                    v-model="form.head"
                    :class="{ 'font-mono text-code': form.head !== '' }"
                    :disabled="areBranchesDisabled"
                    :options="branches"
                    :placeholder="branchPlaceholder"
                    search-placeholder="Buscar branch…"
                    :aria-describedby="describedBy"
                    :aria-invalid="invalid"
                >
                    <template #option="{ option }">
                        <span class="font-mono text-code">{{ option }}</span>
                    </template>
                </BaseSelect>
            </BaseField>

            <div class="flex items-center gap-2 border-t border-border pt-6">
                <BaseButton type="submit" variant="primary" :disabled="form.processing || areBranchesDisabled">
                    <LoaderCircle v-if="form.processing" class="animate-spin" aria-hidden="true" />
                    {{ form.processing ? 'Abrindo…' : 'Abrir revisão' }}
                </BaseButton>
                <BaseButton :href="back.path()" variant="ghost">Cancelar</BaseButton>
            </div>
        </form>
    </div>
</template>
