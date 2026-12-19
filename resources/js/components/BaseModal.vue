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

/** Pulling the title bar down this far, or flicking it faster than the speed below, dismisses the dialog. */
const DISMISS_DISTANCE = 120;
const DISMISS_SPEED = 0.6;

onMounted(sync);
watch(open, sync);

function sync(): void {
    if (!dialog.value || dialog.value.open === open.value) {
        return;
    }

    if (open.value) {
        // A previous swipe leaves the dialog translated off screen.
        dialog.value.style.removeProperty('translate');
        dialog.value.showModal();
        growFromFocusedControl(dialog.value);
        // Chrome would focus the first button and paint its focus ring, so focus the dialog unless a field asks for it...
        (dialog.value.querySelector<HTMLElement>('[autofocus]') ?? dialog.value).focus();
    } else {
        dialog.value.close();
    }
}

/**
 * When a click on a control opened the dialog, it grows out of that control instead of out of its own center.
 * A keyboard opening has no meaningful origin, so the dialog keeps the center.
 */
function growFromFocusedControl(element: HTMLDialogElement): void {
    const source = document.activeElement;

    if (!(source instanceof HTMLElement) || source === document.body || source.matches(':focus-visible')) {
        element.style.removeProperty('--origin');

        return;
    }

    const from = source.getBoundingClientRect();
    const to = element.getBoundingClientRect();

    element.style.setProperty(
        '--origin',
        `${from.left + from.width / 2 - to.left}px ${from.top + from.height / 2 - to.top}px`,
    );
}

function closeOnBackdrop(event: MouseEvent): void {
    if (event.target === dialog.value) {
        open.value = false;
    }
}

// Drag the title bar to dismiss: the dialog follows the pointer, and on release the spring either takes it back or
// lets it go. Pulling upward meets resistance, like a rubber band...
let drag: { pointerId: number; startY: number; samples: { time: number; y: number }[] } | undefined;

function startDrag(event: PointerEvent): void {
    if (event.button !== 0 || (event.target as HTMLElement).closest('button') || !dialog.value) {
        return;
    }

    drag = {
        pointerId: event.pointerId,
        startY: event.clientY,
        samples: [{ time: event.timeStamp, y: event.clientY }],
    };
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    dialog.value.dataset.dragging = '';
}

function moveDrag(event: PointerEvent): void {
    if (!drag || event.pointerId !== drag.pointerId || !dialog.value) {
        return;
    }

    drag.samples.push({ time: event.timeStamp, y: event.clientY });
    drag.samples = drag.samples.slice(-6);
    dialog.value.style.translate = `0 ${rubberBand(event.clientY - drag.startY)}px`;
}

function endDrag(event: PointerEvent): void {
    if (!drag || event.pointerId !== drag.pointerId || !dialog.value) {
        return;
    }

    const distance = event.clientY - drag.startY;
    const first = drag.samples[0];
    const speed = (event.clientY - first.y) / Math.max(event.timeStamp - first.time, 1);
    const dismiss = distance > DISMISS_DISTANCE || (distance > 24 && speed > DISMISS_SPEED);

    drag = undefined;
    delete dialog.value.dataset.dragging;

    if (dismiss) {
        dialog.value.style.translate = `0 ${window.innerHeight}px`;
        open.value = false;
    } else {
        dialog.value.style.removeProperty('translate');
    }
}

function rubberBand(distance: number): number {
    return distance >= 0 ? distance : -Math.pow(-distance, 0.65);
}
</script>

<template>
    <dialog
        ref="dialog"
        tabindex="-1"
        class="sheet material max-h-[85vh] w-[calc(100%-2rem)] flex-col overflow-hidden rounded-2xl border border-border/60 p-0 text-fg shadow-2xl outline-none"
        :class="[widths[width], placements[placement]]"
        :aria-label="title"
        @close="open = false"
        @click="closeOnBackdrop"
    >
        <header
            v-if="!bare"
            class="relative flex shrink-0 touch-none items-start justify-between gap-4 px-6 pt-6 pb-4 select-none"
            @pointerdown="startDrag"
            @pointermove="moveDrag"
            @pointerup="endDrag"
            @pointercancel="endDrag"
        >
            <span
                class="absolute top-2 left-1/2 h-1 w-9 -translate-x-1/2 rounded-full bg-border-strong"
                aria-hidden="true"
            />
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
