<script setup lang="ts">
import { ref } from 'vue';

const checked = defineModel<boolean>({ required: true });

/** Distance in pixels the thumb travels between off and on: track 36 - thumb 16 - 2 x 2 of padding. */
const TRAVEL = 16;

/** Where the thumb sits while a pointer drags it, in pixels from the off position; null when nobody drags. */
const dragOffset = ref<number | null>(null);

let startX = 0;
let startOffset = 0;
let moved = false;
let swallowClick = false;

function startDrag(event: PointerEvent): void {
    if (event.button !== 0) {
        return;
    }

    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    startX = event.clientX;
    startOffset = checked.value ? TRAVEL : 0;
    moved = false;
    dragOffset.value = startOffset;
}

function moveDrag(event: PointerEvent): void {
    if (dragOffset.value === null) {
        return;
    }

    const distance = event.clientX - startX;

    // A tap wobbles a little; only a real movement counts as a drag.
    if (moved || Math.abs(distance) > 3) {
        moved = true;
        dragOffset.value = Math.min(TRAVEL, Math.max(0, startOffset + distance));
    }
}

function endDrag(): void {
    if (dragOffset.value !== null && moved) {
        checked.value = dragOffset.value > TRAVEL / 2;
        swallowClick = true;
    }

    dragOffset.value = null;
}

function toggle(): void {
    if (swallowClick) {
        swallowClick = false;

        return;
    }

    checked.value = !checked.value;
}
</script>

<template>
    <button
        type="button"
        role="switch"
        :aria-checked="checked"
        class="group flex w-full items-center justify-between gap-4 rounded-lg text-left"
        @click="toggle"
    >
        <span class="flex flex-col gap-0.5">
            <slot />
        </span>
        <span
            class="relative inline-flex h-5 w-9 shrink-0 touch-none items-center rounded-full transition-colors duration-150"
            :class="checked ? 'bg-accent' : 'bg-border-strong'"
            @pointerdown="startDrag"
            @pointermove="moveDrag"
            @pointerup="endDrag"
            @pointercancel="endDrag"
        >
            <span
                class="spring-snappy size-4 rounded-full bg-white shadow-md transition-transform"
                :class="[checked ? 'translate-x-4.5' : 'translate-x-0.5', { 'transition-none!': dragOffset !== null }]"
                :style="dragOffset === null ? undefined : { translate: `${2 + dragOffset}px 0` }"
            />
        </span>
    </button>
</template>
