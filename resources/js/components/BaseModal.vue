<script setup lang="ts">
import { X } from '@lucide/vue';
import { onMounted, ref, watch } from 'vue';

import BaseButton from '@/components/BaseButton.vue';

withDefaults(
    defineProps<{
        title: string;
        description?: string;
        width?: 'md' | 'lg';
        placement?: 'center' | 'top';
        /** Drops the title bar, for dialogs that lay out their own top, such as the command palette. */
        bare?: boolean;
    }>(),
    { width: 'md', placement: 'center', bare: false },
);

const open = defineModel<boolean>('open', { required: true });
const dialog = ref<HTMLDialogElement>();

const widths = { md: 'max-w-lg', lg: 'max-w-2xl' };
const placements = { center: 'm-auto', top: 'mx-auto mt-[12vh]' };

onMounted(sync);
watch(open, sync);

function sync(): void {
    if (!dialog.value || dialog.value.open === open.value) {
        return;
    }

    if (open.value) {
        dialog.value.showModal();
        // Chrome would focus the first button and paint its focus ring, so focus the dialog unless a field asks for it...
        (dialog.value.querySelector<HTMLElement>('[autofocus]') ?? dialog.value).focus();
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
        tabindex="-1"
        class="max-h-[85vh] w-[calc(100%-2rem)] flex-col overflow-hidden rounded-xl border border-border bg-raised p-0 text-fg shadow-2xl shadow-black/10 outline-none open:flex open:animate-dialog-in backdrop:bg-backdrop open:backdrop:animate-fade-in"
        :class="[widths[width], placements[placement]]"
        :aria-label="title"
        @close="open = false"
        @click="closeOnBackdrop"
    >
        <header v-if="!bare" class="flex shrink-0 items-start justify-between gap-4 px-6 pt-5 pb-4">
            <div class="flex flex-col gap-1">
                <h2 class="text-lg font-semibold tracking-tight">{{ title }}</h2>
                <p v-if="description" class="text-sm text-fg-muted">{{ description }}</p>
            </div>
            <BaseButton
                variant="ghost"
                size="icon"
                class="-mt-1 -mr-2"
                aria-label="Fechar"
                title="Fechar (Esc)"
                @click="open = false"
            >
                <X />
            </BaseButton>
        </header>
        <div class="min-h-0 overflow-y-auto" :class="{ 'px-6 pb-6': !bare }">
            <slot />
        </div>
    </dialog>
</template>
