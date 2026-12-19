<script setup lang="ts" generic="T extends string">
import { Check } from '@lucide/vue';

defineProps<{
    name: string;
    value: T;
    label: string;
}>();

const model = defineModel<T>({ required: true });
</script>

<template>
    <label
        class="group relative flex cursor-pointer flex-col gap-2 rounded-lg border border-border bg-canvas p-3 transition-colors duration-150 hover:border-border-strong has-checked:border-accent has-checked:bg-accent-soft/40 has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-accent"
    >
        <input v-model="model" type="radio" class="sr-only" :name="name" :value="value" />
        <span class="flex items-center justify-between gap-2 text-sm font-medium text-fg">
            {{ label }}
            <Check class="size-3.5 text-accent opacity-0 transition-opacity group-has-checked:opacity-100" />
        </span>
        <slot />
    </label>
</template>
