<script setup lang="ts" generic="T extends string">
import type { Component } from 'vue';

defineProps<{
    name: string;
    label: string;
    options: { value: T; label: string; icon?: Component }[];
}>();

const model = defineModel<T>({ required: true });
</script>

<template>
    <div role="radiogroup" :aria-label="label" class="flex rounded-lg border border-border bg-canvas p-0.5">
        <label
            v-for="option in options"
            :key="option.value"
            class="relative flex h-8 flex-1 cursor-pointer items-center justify-center gap-1.5 rounded-md text-sm text-fg-muted transition-colors duration-150 hover:text-fg has-checked:bg-raised has-checked:text-fg has-checked:shadow-sm has-checked:ring-1 has-checked:ring-border-strong has-focus-visible:outline-2 has-focus-visible:outline-accent"
        >
            <input v-model="model" type="radio" class="sr-only" :name="name" :value="option.value" />
            <component :is="option.icon" v-if="option.icon" class="size-4" />
            {{ option.label }}
        </label>
    </div>
</template>
