<script setup lang="ts">
import { Head } from '@inertiajs/vue3';
import { FolderGit2 } from '@lucide/vue';

import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
</script>

<template>
    <Head title="Repositórios" />

    <PageHeader title="Repositórios" description="Os repositórios git locais cujas mudanças você revisa." />

    <div class="mx-auto w-full max-w-5xl px-8 py-8">
        <EmptyState
            :icon="FolderGit2"
            title="Nenhum repositório cadastrado"
            description="Os repositórios que você cadastrar aparecem aqui."
        />
    </div>
</template>
