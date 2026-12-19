<script setup lang="ts">
import { Head } from '@inertiajs/vue3';

import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
</script>

<template>
    <Head title="Repositórios" />

    <PageHeader title="Repositórios" description="Os repositórios git locais cujas mudanças você revisa." />

    <div class="px-8 py-6">
        <EmptyState
            title="Nenhum repositório cadastrado"
            description="Os repositórios que você cadastrar aparecem aqui."
        />
    </div>
</template>
