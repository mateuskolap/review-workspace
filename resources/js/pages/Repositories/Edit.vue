<script setup lang="ts">
import { Head } from '@inertiajs/vue3';

import PageHeader from '@/components/PageHeader.vue';
import RepositoryForm from '@/components/RepositoryForm.vue';
import type { Repository } from '@/types/models';

defineProps<{
    repository: Repository;
    branches: string[];
}>();
</script>

<template>
    <Head :title="`Editar ${repository.name}`" />

    <PageHeader :title="`Editar ${repository.name}`" description="Se a pasta mudou de lugar, informe o novo caminho." />

    <div class="mx-auto w-full max-w-5xl px-8 py-8">
        <div class="max-w-2xl">
            <RepositoryForm :repository="repository" :branches="branches" />
        </div>
    </div>
</template>
