<script setup lang="ts">
const checked = defineModel<boolean>({ required: true });
</script>

<template>
    <button
        type="button"
        role="switch"
        :aria-checked="checked"
        class="group flex w-full items-center justify-between gap-4 rounded-lg text-left"
        @click="checked = !checked"
    >
        <span class="flex flex-col gap-0.5">
            <slot />
        </span>
        <span
            class="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors duration-150"
            :class="checked ? 'bg-accent' : 'bg-border-strong'"
        >
            <span
                class="size-4 rounded-full bg-raised shadow-sm transition-transform duration-150"
                :class="checked ? 'translate-x-4.5' : 'translate-x-0.5'"
            />
        </span>
    </button>
</template>
