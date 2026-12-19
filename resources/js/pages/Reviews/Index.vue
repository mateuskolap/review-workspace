<script setup lang="ts">
import { Head } from '@inertiajs/vue3';
import { ListChecks } from '@lucide/vue';

import EmptyState from '@/components/EmptyState.vue';
import PageHeader from '@/components/PageHeader.vue';
</script>

<template>
    <Head title="Revisões" />

    <PageHeader title="Revisões" description="As revisões abertas e concluídas." />

    <div class="mx-auto w-full max-w-5xl px-8 py-8">
        <EmptyState
            :icon="ListChecks"
            title="Nenhuma revisão por aqui"
            description="As revisões que você abrir aparecem aqui."
        />
    </div>
</template>
