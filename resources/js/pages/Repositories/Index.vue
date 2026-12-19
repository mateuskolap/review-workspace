<script setup lang="ts">
import { Head, router } from '@inertiajs/vue3';
import { FolderGit2, GitBranch, GitPullRequestCreateArrow, Pencil, Plus, Trash2 } from '@lucide/vue';
import { ref } from 'vue';

import BaseButton from '@/components/BaseButton.vue';
import BaseModal from '@/components/BaseModal.vue';
import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
import type { Repository } from '@/types/models';

defineProps<{
    repositories: Repository[];
}>();

const removing = ref<Repository | null>(null);
const isRemoveOpen = ref(false);
const isRemoveProcessing = ref(false);

function confirmRemoval(repository: Repository): void {
    removing.value = repository;
    isRemoveOpen.value = true;
}

function remove(): void {
    if (!removing.value) {
        return;
    }

    router.delete(`/repositories/${removing.value.id}`, {
        preserveScroll: true,
        onStart: () => (isRemoveProcessing.value = true),
        onSuccess: () => (isRemoveOpen.value = false),
        onFinish: () => (isRemoveProcessing.value = false),
    });
}
</script>

<template>
    <Head title="Repositórios" />

    <PageHeader
        title="Repositórios"
        description="Os repositórios git locais cujas mudanças você revisa."
        transition-name="title-repositories"
    >
        <template v-if="repositories.length > 0" #actions>
            <BaseButton href="/repositories/create" variant="primary">
                <Plus />
                Cadastrar repositório
            </BaseButton>
        </template>
    </PageHeader>

    <div class="mx-auto w-full max-w-5xl px-8 py-8">
        <EmptyState
            v-if="repositories.length === 0"
            :icon="FolderGit2"
            title="Nenhum repositório cadastrado"
            description="Cadastre a pasta de um repositório git local para começar a revisar as mudanças feitas nele."
        >
            <BaseButton href="/repositories/create" variant="primary">
                <Plus />
                Cadastrar repositório
            </BaseButton>
        </EmptyState>

        <ul v-else class="divide-y divide-border overflow-hidden rounded-xl border border-border bg-raised">
            <li v-for="repository in repositories" :key="repository.id" class="flex items-center gap-4 px-5 py-4">
                <span class="flex size-9 shrink-0 items-center justify-center rounded-lg bg-selected text-fg-muted">
                    <FolderGit2 class="size-4.5" />
                </span>
                <div class="flex min-w-0 flex-1 flex-col gap-0.5">
                    <span class="truncate font-medium text-fg">{{ repository.name }}</span>
                    <span class="truncate font-mono text-sm text-fg-muted" :title="repository.path">
                        {{ repository.path }}
                    </span>
                </div>
                <span
                    class="hidden shrink-0 items-center gap-1.5 rounded-md border border-border px-2 py-0.5 font-mono text-sm text-fg-muted sm:flex"
                    title="Branch padrão"
                >
                    <GitBranch class="size-3.5 text-fg-subtle" />
                    {{ repository.default_branch }}
                </span>
                <div class="flex shrink-0 items-center gap-1">
                    <BaseButton
                        :href="`/reviews/create?repository=${repository.id}`"
                        variant="ghost"
                        size="icon"
                        :aria-label="`Nova revisão em ${repository.name}`"
                        title="Nova revisão"
                    >
                        <GitPullRequestCreateArrow />
                    </BaseButton>
                    <BaseButton
                        :href="`/repositories/${repository.id}/edit`"
                        variant="ghost"
                        size="icon"
                        :aria-label="`Editar ${repository.name}`"
                        title="Editar"
                    >
                        <Pencil />
                    </BaseButton>
                    <BaseButton
                        variant="ghost"
                        size="icon"
                        :aria-label="`Remover ${repository.name}`"
                        title="Remover"
                        @click="confirmRemoval(repository)"
                    >
                        <Trash2 />
                    </BaseButton>
                </div>
            </li>
        </ul>

        <BaseModal v-model:open="isRemoveOpen" title="Remover repositório">
            <div v-if="removing" class="flex flex-col gap-6">
                <div class="flex flex-col gap-2">
                    <p class="text-fg-muted">
                        <span class="font-medium text-fg">{{ removing.name }}</span> sai do painel. Nenhum arquivo em
                        <code class="font-mono text-code break-all text-fg">{{ removing.path }}</code> é alterado ou
                        apagado.
                    </p>
                    <p v-if="removing.reviews_count" class="text-fg-muted">
                        {{
                            removing.reviews_count === 1
                                ? 'A revisão dele também é removida do painel.'
                                : `As ${removing.reviews_count} revisões dele também são removidas do painel.`
                        }}
                    </p>
                </div>
                <div class="flex justify-end gap-2">
                    <BaseButton variant="ghost" @click="isRemoveOpen = false">Cancelar</BaseButton>
                    <BaseButton variant="danger" :disabled="isRemoveProcessing" @click="remove">Remover</BaseButton>
                </div>
            </div>
        </BaseModal>
    </div>
</template>
