<script setup lang="ts">
withDefaults(
    defineProps<{
        placeholder: string;
        rows?: number;
    }>(),
    { rows: 5 },
);

const model = defineModel<string>({ required: true });
</script>

<template>
    <textarea
        v-model="model"
        :placeholder="placeholder"
        :rows="rows"
        class="w-full resize-y rounded-md border border-border-strong bg-canvas px-3 py-2 text-fg transition-colors duration-100 placeholder:text-fg-subtle hover:border-fg-subtle aria-invalid:border-danger disabled:opacity-60"
    />
</template>
