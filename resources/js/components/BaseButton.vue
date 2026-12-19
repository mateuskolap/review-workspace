<script setup lang="ts">
withDefaults(
    defineProps<{
        variant?: 'primary' | 'secondary' | 'ghost';
        type?: 'button' | 'submit' | 'reset';
    }>(),
    { variant: 'secondary', type: 'button' },
);

const variants = {
    primary: 'bg-accent text-accent-fg hover:bg-accent-hover',
    secondary: 'border border-border-strong bg-raised text-fg hover:bg-surface',
    ghost: 'text-fg-muted hover:bg-raised hover:text-fg',
};
</script>

<template>
    <button
        :type="type"
        class="inline-flex items-center justify-center gap-2 rounded-md px-3 py-1.5 text-sm font-medium transition-colors disabled:pointer-events-none disabled:opacity-50"
        :class="variants[variant]"
    >
        <slot />
    </button>
</template>
