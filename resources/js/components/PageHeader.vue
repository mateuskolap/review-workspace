<script setup lang="ts">
defineProps<{
    title: string;
    description?: string;
}>();
</script>

<template>
    <header class="border-b border-border">
        <div class="mx-auto flex w-full max-w-5xl flex-col gap-1.5 px-8 pt-8 pb-6">
            <h1 class="text-2xl font-semibold tracking-tight text-fg">{{ title }}</h1>
            <p v-if="description" class="max-w-prose text-fg-muted">{{ description }}</p>
        </div>
    </header>
</template>
