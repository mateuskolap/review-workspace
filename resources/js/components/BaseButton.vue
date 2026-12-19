<script setup lang="ts">
withDefaults(
    defineProps<{
        variant?: 'primary' | 'secondary' | 'ghost';
        size?: 'md' | 'icon';
        type?: 'button' | 'submit' | 'reset';
    }>(),
    { variant: 'secondary', size: 'md', type: 'button' },
);

const variants = {
    primary: 'bg-accent text-accent-fg hover:bg-accent-hover',
    secondary: 'border border-border-strong bg-raised text-fg hover:bg-selected',
    ghost: 'text-fg-muted hover:bg-selected hover:text-fg',
};

const sizes = {
    md: 'h-8 gap-2 px-3 text-base',
    icon: 'size-8',
};
</script>

<template>
    <button
        :type="type"
        class="inline-flex shrink-0 items-center justify-center rounded-md font-medium transition-colors duration-150 disabled:pointer-events-none disabled:opacity-50"
        :class="[variants[variant], sizes[size]]"
    >
        <slot />
    </button>
</template>
