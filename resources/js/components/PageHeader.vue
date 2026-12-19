<script setup lang="ts">
defineProps<{
    title: string;
    description?: string;
}>();
</script>

<template>
    <header class="flex flex-col gap-1 border-b border-border px-8 py-6">
        <h1 class="text-xl font-semibold tracking-tight text-fg">{{ title }}</h1>
        <p v-if="description" class="text-sm text-fg-muted">{{ description }}</p>
    </header>
</template>
