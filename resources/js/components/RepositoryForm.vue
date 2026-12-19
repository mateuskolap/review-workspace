<script setup lang="ts">
import { useForm, useHttp } from '@inertiajs/vue3';
import { LoaderCircle } from '@lucide/vue';
import { computed, onMounted, ref } from 'vue';

import BaseButton from '@/components/BaseButton.vue';
import BaseField from '@/components/BaseField.vue';
import BaseInput from '@/components/BaseInput.vue';
import BaseSelect from '@/components/BaseSelect.vue';
import type { Repository } from '@/types/models';

interface Inspection {
    path: string;
    name: string;
    default_branch: string | null;
    branches: string[];
}

const props = defineProps<{
    /** The repository being edited; without it, the form registers a new one. */
    repository?: Repository;
    branches?: string[];
}>();

const form = useForm({
    path: props.repository?.path ?? '',
    name: props.repository?.name ?? '',
    default_branch: props.repository?.default_branch ?? '',
});

// The repository being edited may keep its own path, so the inspection leaves it out of the duplicate check...
const inspection = useHttp<{ path: string; repository: number | null }, Inspection>({
    path: '',
    repository: props.repository?.id ?? null,
});

const pathInput = ref<InstanceType<typeof BaseInput>>();

const branches = ref(props.branches ?? []);
const inspectedPath = ref(props.repository?.path ?? '');
const suggestedName = ref<string | null>(null);

onMounted(() => {
    if (!props.repository) {
        (pathInput.value?.$el as HTMLInputElement | undefined)?.focus();
    }
});

const pathError = computed(() => form.errors.path ?? inspection.errors.path);

const pathHint = computed(() =>
    inspection.processing ? 'Lendo o repositório…' : 'O caminho absoluto da raiz do repositório git.',
);

const branchPlaceholder = computed(() =>
    branches.value.length === 0 ? 'Informe o caminho para listar as branches' : 'Escolha uma branch',
);

/** Reads the repository at the typed path and fills in the suggestions, without overwriting a name the reviewer typed. */
async function inspect(): Promise<void> {
    const path = form.path.trim();

    if (path === '' || path === inspectedPath.value) {
        return;
    }

    inspectedPath.value = path;
    form.clearErrors('path');
    inspection.cancel();
    inspection.clearErrors();
    inspection.path = path;

    const result = await inspection.get('/repository-inspection').catch(() => undefined);

    if (!result) {
        branches.value = [];

        return;
    }

    branches.value = result.branches;

    if (form.name === '' || form.name === suggestedName.value) {
        form.name = result.name;
    }

    suggestedName.value = result.name;

    if (!result.branches.includes(form.default_branch)) {
        form.default_branch = result.default_branch ?? '';
    }
}

function submit(): void {
    if (props.repository) {
        form.put(`/repositories/${props.repository.id}`);
    } else {
        form.post('/repositories');
    }
}
</script>

<template>
    <form class="flex flex-col gap-6" novalidate @submit.prevent="submit">
        <BaseField v-slot="{ id, describedBy, invalid }" label="Caminho" :hint="pathHint" :error="pathError">
            <div class="relative">
                <BaseInput
                    :id="id"
                    ref="pathInput"
                    v-model="form.path"
                    name="path"
                    class="font-mono text-code"
                    :class="{ 'pr-9': inspection.processing }"
                    placeholder="/home/você/projetos/meu-app"
                    autocomplete="off"
                    spellcheck="false"
                    :aria-describedby="describedBy"
                    :aria-invalid="invalid"
                    @change="inspect"
                />
                <LoaderCircle
                    v-if="inspection.processing"
                    class="absolute top-1/2 right-3 -translate-y-1/2 animate-spin text-fg-subtle"
                    aria-hidden="true"
                />
            </div>
        </BaseField>

        <BaseField
            v-slot="{ id, describedBy, invalid }"
            label="Nome"
            hint="Como o repositório aparece no painel. Sugerido a partir do nome da pasta."
            :error="form.errors.name"
        >
            <BaseInput
                :id="id"
                v-model="form.name"
                name="name"
                placeholder="Ex.: meu-app"
                autocomplete="off"
                :aria-describedby="describedBy"
                :aria-invalid="invalid"
            />
        </BaseField>

        <BaseField
            v-slot="{ id, describedBy, invalid }"
            label="Branch padrão"
            hint="A branch base sugerida ao abrir uma revisão. Sugerida pelo origin/HEAD, ou main/master."
            :error="form.errors.default_branch"
        >
            <BaseSelect
                :id="id"
                v-model="form.default_branch"
                name="default_branch"
                :class="{ 'font-mono text-code': form.default_branch !== '' }"
                :disabled="branches.length === 0"
                :aria-describedby="describedBy"
                :options="branches"
                :placeholder="branchPlaceholder"
                search-placeholder="Buscar branch…"
                :aria-invalid="invalid"
            >
                <template #option="{ option }">
                    <span class="font-mono text-code">{{ option }}</span>
                </template>
            </BaseSelect>
        </BaseField>

        <div class="flex items-center gap-2 border-t border-border pt-6">
            <BaseButton type="submit" variant="primary" :disabled="form.processing">
                {{ repository ? 'Salvar alterações' : 'Cadastrar' }}
            </BaseButton>
            <BaseButton href="/repositories" variant="ghost">Cancelar</BaseButton>
        </div>
    </form>
</template>
