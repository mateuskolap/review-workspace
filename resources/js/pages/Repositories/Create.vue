<script setup lang="ts">
import { Head } from '@inertiajs/vue3';

import PageHeader from '@/components/PageHeader.vue';
import RepositoryForm from '@/components/RepositoryForm.vue';
</script>

<template>
    <Head title="Cadastrar repositório" />

    <PageHeader
        title="Cadastrar repositório"
        description="Informe a pasta de um repositório git local. O nome e a branch padrão são sugeridos a partir dela."
    />

    <div class="mx-auto w-full max-w-5xl px-8 py-8">
        <div class="max-w-2xl">
            <RepositoryForm />
        </div>
    </div>
</template>
