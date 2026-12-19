<script setup lang="ts">
defineProps<{
    title: string;
    description?: string;
}>();
</script>

<template>
    <header class="border-b border-border">
        <div class="mx-auto flex w-full max-w-5xl items-end justify-between gap-6 px-8 pt-8 pb-6">
            <div class="flex flex-col gap-1.5">
                <h1 class="text-2xl font-semibold tracking-tight text-fg">{{ title }}</h1>
                <p v-if="description" class="max-w-prose text-fg-muted">{{ description }}</p>
                <slot name="meta" />
            </div>
            <div v-if="$slots.actions" class="flex shrink-0 items-center gap-2">
                <slot name="actions" />
            </div>
        </div>
    </header>
</template>
