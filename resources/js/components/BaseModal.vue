<script setup lang="ts">
import { onMounted, ref, watch } from 'vue';

import BaseButton from '@/components/BaseButton.vue';

defineProps<{
    title: string;
}>();

const open = defineModel<boolean>('open', { required: true });
const dialog = ref<HTMLDialogElement>();

onMounted(sync);
watch(open, sync);

function sync(): void {
    if (!dialog.value || dialog.value.open === open.value) {
        return;
    }

    if (open.value) {
        dialog.value.showModal();
    } else {
        dialog.value.close();
    }
}

function closeOnBackdrop(event: MouseEvent): void {
    if (event.target === dialog.value) {
        open.value = false;
    }
}
</script>

<template>
    <dialog
        ref="dialog"
        class="m-auto w-full max-w-lg rounded-lg border border-border bg-raised p-0 text-fg shadow-xl backdrop:bg-backdrop"
        :aria-label="title"
        @close="open = false"
        @click="closeOnBackdrop"
    >
        <div class="flex items-center justify-between gap-4 border-b border-border px-5 py-3">
            <h2 class="text-sm font-semibold">{{ title }}</h2>
            <BaseButton variant="ghost" aria-label="Fechar" @click="open = false">Esc</BaseButton>
        </div>
        <div class="px-5 py-4">
            <slot />
        </div>
    </dialog>
</template>
