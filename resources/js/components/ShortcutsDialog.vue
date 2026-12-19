<script setup lang="ts">
import BaseModal from '@/components/BaseModal.vue';
import KeyboardKey from '@/components/KeyboardKey.vue';
import { useShortcutsHelp } from '@/composables/useShortcuts';

const { shortcuts, isOpen, toggle } = useShortcutsHelp();

function closeOnHelpKey(event: KeyboardEvent): void {
    if (event.key === '?') {
        event.preventDefault();
        toggle();
    }
}
</script>

<template>
    <BaseModal v-model:open="isOpen" title="Atalhos de teclado" @keydown="closeOnHelpKey">
        <ul class="flex flex-col divide-y divide-border">
            <li
                v-for="shortcut in shortcuts"
                :key="shortcut.key"
                class="flex items-center justify-between gap-4 py-2 text-sm"
            >
                <span class="text-fg-muted">{{ shortcut.description }}</span>
                <KeyboardKey>{{ shortcut.key }}</KeyboardKey>
            </li>
        </ul>
        <p class="mt-4 text-xs text-fg-subtle">Os atalhos não funcionam enquanto você digita em um campo de texto.</p>
    </BaseModal>
</template>
