<script setup lang="ts">
defineProps<{
    /** Required so every field shows a short example or hint before it is filled in. */
    placeholder: string;
}>();

const model = defineModel<string>({ required: true });
</script>

<template>
    <input
        v-model="model"
        :placeholder="placeholder"
        class="h-9 w-full rounded-md border border-border-strong bg-canvas px-3 text-fg transition-colors duration-100 placeholder:text-fg-subtle hover:border-fg-subtle aria-invalid:border-danger disabled:opacity-60"
    />
</template>
