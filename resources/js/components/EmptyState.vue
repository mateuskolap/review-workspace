<script setup lang="ts">
import type { Component } from 'vue';

defineProps<{
    title: string;
    description?: string;
    icon?: Component;
}>();
</script>

<template>
    <div
        class="flex flex-col items-center justify-center gap-3 rounded-xl border border-dashed border-border-strong px-6 py-16 text-center"
    >
        <span v-if="icon" class="flex size-10 items-center justify-center rounded-full bg-selected text-fg-muted">
            <component :is="icon" class="size-5" />
        </span>
        <div class="flex flex-col gap-1">
            <p class="font-medium text-fg">{{ title }}</p>
            <p v-if="description" class="max-w-sm text-sm text-fg-muted">{{ description }}</p>
        </div>
        <div v-if="$slots.default" class="mt-2">
            <slot />
        </div>
    </div>
</template>
