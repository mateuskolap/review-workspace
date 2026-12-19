<script setup lang="ts">
import { Link } from '@inertiajs/vue3';

withDefaults(
    defineProps<{
        variant?: 'primary' | 'secondary' | 'ghost' | 'danger';
        size?: 'md' | 'icon';
        type?: 'button' | 'submit' | 'reset';
        /** Renders an Inertia link that looks like a button. */
        href?: string;
    }>(),
    { variant: 'secondary', size: 'md', type: 'button', href: undefined },
);

const variants = {
    primary: 'bg-accent text-accent-fg hover:bg-accent-hover active:bg-accent-hover',
    secondary: 'border border-border-strong bg-raised text-fg shadow-sm hover:bg-selected',
    ghost: 'text-fg-muted hover:bg-selected hover:text-fg active:bg-selected',
    danger: 'bg-danger text-danger-fg hover:bg-danger-hover active:bg-danger-hover',
};

const sizes = {
    md: 'h-8 gap-2 px-3 text-base',
    icon: 'size-8',
};
</script>

<template>
    <component
        :is="href ? Link : 'button'"
        :href="href"
        :type="href ? undefined : type"
        class="press inline-flex shrink-0 items-center justify-center rounded-md font-medium disabled:pointer-events-none disabled:opacity-50"
        :class="[variants[variant], sizes[size]]"
    >
        <slot />
    </component>
</template>
