<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';

import KeyboardKey from '@/components/KeyboardKey.vue';
import PageHeader from '@/components/PageHeader.vue';

const sections = [
    {
        title: 'Repositórios',
        description: 'Os repositórios git locais cujas mudanças você revisa.',
        href: '/repositories',
    },
    {
        title: 'Revisões',
        description: 'As revisões abertas e concluídas, com o roteiro de cada mudança.',
        href: '/reviews',
    },
];
</script>

<template>
    <Head title="Início" />

    <PageHeader
        title="Início"
        description="Revisão de código guiada pela sua IA local: um roteiro passo a passo, em ordem de dependência, com a explicação de cada alteração."
    />

    <div class="flex flex-col gap-6 px-8 py-6">
        <div class="grid gap-4 sm:grid-cols-2">
            <Link
                v-for="section in sections"
                :key="section.href"
                :href="section.href"
                class="flex flex-col gap-1 rounded-lg border border-border bg-raised p-5 transition-colors hover:border-border-strong"
            >
                <span class="text-sm font-semibold text-fg">{{ section.title }}</span>
                <span class="text-sm text-fg-muted">{{ section.description }}</span>
            </Link>
        </div>

        <p class="flex items-center gap-2 text-sm text-fg-subtle">
            Pressione <KeyboardKey>?</KeyboardKey> para ver os atalhos de teclado.
        </p>
    </div>
</template>
