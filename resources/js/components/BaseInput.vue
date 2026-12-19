<script setup lang="ts">
const model = defineModel<string>({ required: true });
</script>

<template>
    <input
        v-model="model"
        class="h-9 w-full rounded-md border border-border-strong bg-canvas px-3 text-fg transition-colors duration-150 placeholder:text-fg-subtle hover:border-fg-subtle aria-invalid:border-danger disabled:opacity-60"
    />
</template>
