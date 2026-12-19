<script setup lang="ts" generic="T extends string">
import { computed, type Component } from 'vue';

const props = defineProps<{
    name: string;
    label: string;
    options: { value: T; label: string; icon?: Component }[];
}>();

const model = defineModel<T>({ required: true });

const selected = computed(() => props.options.findIndex((option) => option.value === model.value));
</script>

<template>
    <div role="radiogroup" :aria-label="label" class="relative flex rounded-lg border border-border bg-surface p-0.5">
        <!-- The raised thumb slides to the chosen option on a spring; the options are equal in width, so one thumb
             width per index is exactly where it belongs... -->
        <span
            v-if="selected >= 0"
            class="spring-snappy pointer-events-none absolute inset-y-0.5 left-0.5 rounded-md bg-thumb shadow-md transition-transform"
            :style="{ width: `calc((100% - 0.25rem) / ${options.length})`, translate: `${selected * 100}% 0` }"
            aria-hidden="true"
        />
        <label
            v-for="option in options"
            :key="option.value"
            class="relative flex h-8 flex-1 cursor-pointer items-center justify-center gap-1.5 rounded-md text-sm text-fg-muted transition-colors duration-100 hover:text-fg active:text-fg has-checked:text-fg has-focus-visible:outline-2 has-focus-visible:outline-accent"
        >
            <input v-model="model" type="radio" class="sr-only" :name="name" :value="option.value" />
            <component :is="option.icon" v-if="option.icon" class="size-4" />
            {{ option.label }}
        </label>
    </div>
</template>
