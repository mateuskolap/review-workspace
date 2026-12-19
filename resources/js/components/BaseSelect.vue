<script setup lang="ts">
import { ChevronDown } from '@lucide/vue';

defineOptions({ inheritAttrs: false });

const model = defineModel<string>({ required: true });
</script>

<template>
    <div class="relative">
        <select
            v-model="model"
            v-bind="$attrs"
            class="h-9 w-full appearance-none rounded-md border border-border-strong bg-canvas pr-9 pl-3 text-fg transition-colors duration-150 hover:border-fg-subtle aria-invalid:border-danger disabled:opacity-60"
        >
            <slot />
        </select>
        <ChevronDown class="pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 text-fg-subtle" />
    </div>
</template>
