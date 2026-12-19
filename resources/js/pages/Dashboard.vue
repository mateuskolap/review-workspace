<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';
import { ArrowRight, FolderGit2, ListChecks } from '@lucide/vue';

import KeyboardKey from '@/components/KeyboardKey.vue';
import PageHeader from '@/components/PageHeader.vue';

const sections = [
    {
        title: 'Repositórios',
        description: 'Os repositórios git locais cujas mudanças você revisa.',
        href: '/repositories',
        icon: FolderGit2,
        transitionName: 'title-repositories',
    },
    {
        title: 'Revisões',
        description: 'As revisões abertas e concluídas, com o roteiro de cada mudança.',
        href: '/reviews',
        icon: ListChecks,
        transitionName: 'title-reviews',
    },
];
</script>

<template>
    <Head title="Início" />

    <PageHeader
        title="Início"
        description="Revisão de código guiada pela sua IA local: um roteiro passo a passo, em ordem de dependência, com a explicação de cada alteração."
    />

    <div class="mx-auto flex w-full max-w-5xl flex-col gap-8 px-8 py-8">
        <div class="grid gap-4 sm:grid-cols-2">
            <Link
                v-for="section in sections"
                :key="section.href"
                :href="section.href"
                view-transition
                class="group press flex items-start gap-4 rounded-xl border border-border bg-raised p-5 [--press-scale:0.985] hover:border-border-strong hover:shadow-md"
            >
                <span class="flex size-9 shrink-0 items-center justify-center rounded-lg bg-selected text-fg-muted">
                    <component :is="section.icon" class="size-4.5" />
                </span>
                <span class="flex flex-1 flex-col gap-1">
                    <span class="w-fit font-semibold text-fg" :style="{ viewTransitionName: section.transitionName }">{{
                        section.title
                    }}</span>
                    <span class="text-sm text-fg-muted">{{ section.description }}</span>
                </span>
                <ArrowRight
                    class="spring-snappy mt-0.5 text-fg-subtle transition-transform group-hover:translate-x-0.5 group-hover:text-fg-muted"
                />
            </Link>
        </div>

        <p class="flex items-center gap-2 text-sm text-fg-subtle">
            Pressione <KeyboardKey>?</KeyboardKey> para ver os atalhos de teclado.
        </p>
    </div>
</template>
