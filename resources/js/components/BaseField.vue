<script setup lang="ts">
import { computed, useId } from 'vue';

const props = defineProps<{
    label: string;
    hint?: string;
    error?: string;
}>();

const id = useId();
const messageId = `${id}-message`;
const message = computed(() => props.error ?? props.hint);
</script>

<template>
    <div class="flex flex-col gap-1.5">
        <label :for="id" class="text-sm font-medium text-fg">{{ label }}</label>
        <slot :id="id" :described-by="message ? messageId : undefined" :invalid="Boolean(error)" />
        <p v-if="message" :id="messageId" class="text-sm" :class="error ? 'text-danger' : 'text-fg-subtle'">
            {{ message }}
        </p>
    </div>
</template>
