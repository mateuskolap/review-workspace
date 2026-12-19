<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { GitCompareArrows, Keyboard, Palette, PanelLeftClose, PanelLeftOpen, Search } from '@lucide/vue';
import { computed, nextTick, ref } from 'vue';

import AppearanceDialog from '@/components/AppearanceDialog.vue';
import BaseButton from '@/components/BaseButton.vue';
import CommandPalette from '@/components/CommandPalette.vue';
import KeyboardKey from '@/components/KeyboardKey.vue';
import ShortcutsDialog from '@/components/ShortcutsDialog.vue';
import { useShortcutKeys, useShortcuts, useShortcutsHelp } from '@/composables/useShortcuts';
import { useSidebar } from '@/composables/useSidebar';
import { destinations, isCurrent } from '@/navigation';

const page = usePage();
const help = useShortcutsHelp();
const sidebar = useSidebar();
const isAppearanceOpen = ref(false);
const isPaletteOpen = ref(false);
const openButton = ref<InstanceType<typeof BaseButton>>();
const closeButton = ref<InstanceType<typeof BaseButton>>();

const paletteShortcut = {
    key: 'k',
    mod: true,
    description: 'Ir para uma página',
    handler: () => (isPaletteOpen.value = !isPaletteOpen.value),
};

const sidebarShortcut = {
    key: 'b',
    mod: true,
    description: 'Abrir ou fechar a barra lateral',
    handler: sidebar.toggle,
};

const paletteKeys = useShortcutKeys(paletteShortcut);
const sidebarKeys = useShortcutKeys(sidebarShortcut);
const sidebarHint = computed(() => sidebarKeys.value.join('+'));

useShortcuts([paletteShortcut, sidebarShortcut, { key: '?', description: 'Mostrar os atalhos', handler: help.toggle }]);

/** Toggles from a button and hands focus to the button that takes its place, once it shows up. */
async function toggleSidebarFromButton(): Promise<void> {
    sidebar.toggle();
    await nextTick();

    const target = (sidebar.isOpen.value ? closeButton.value : openButton.value)?.$el as HTMLElement | undefined;

    if (target) {
        focusWhenVisible(target);
    }
}

/** Both buttons appear through a transition, and a hidden element can't take focus, so wait a few frames for it. */
function focusWhenVisible(element: HTMLElement, frames = 60): void {
    if (element.checkVisibility({ visibilityProperty: true })) {
        element.focus();
    } else if (frames > 0) {
        requestAnimationFrame(() => focusWhenVisible(element, frames - 1));
    }
}
</script>

<template>
    <div class="flex min-h-screen">
        <aside
            id="sidebar"
            class="sticky top-0 h-screen w-60 shrink-0 overflow-hidden border-r border-border bg-surface transition-[width,visibility] spring-smooth [view-transition-name:sidebar] sidebar-closed:invisible sidebar-closed:w-0 sidebar-closed:border-r-0"
        >
            <div class="flex h-full w-60 flex-col">
                <div class="flex items-center justify-between gap-2 pt-4 pr-3 pb-3 pl-5">
                    <Link href="/" class="flex min-w-0 items-center gap-2.5">
                        <span
                            class="flex size-7 shrink-0 items-center justify-center rounded-lg bg-accent text-accent-fg"
                        >
                            <GitCompareArrows class="size-4" />
                        </span>
                        <span class="truncate font-semibold tracking-tight text-fg">{{ page.props.name }}</span>
                    </Link>
                    <BaseButton
                        ref="closeButton"
                        variant="ghost"
                        size="icon"
                        aria-label="Fechar a barra lateral"
                        aria-controls="sidebar"
                        :aria-expanded="sidebar.isOpen.value"
                        :title="`Fechar a barra lateral (${sidebarHint})`"
                        @click="toggleSidebarFromButton"
                    >
                        <PanelLeftClose />
                    </BaseButton>
                </div>

                <div class="px-3 pb-2">
                    <button
                        type="button"
                        class="flex h-8 w-full items-center gap-2.5 rounded-md border border-border bg-canvas px-2.5 text-fg-subtle transition-colors duration-100 hover:border-border-strong hover:text-fg-muted active:bg-selected"
                        @click="isPaletteOpen = true"
                    >
                        <Search />
                        Ir para…
                        <span class="ml-auto flex items-center gap-0.5">
                            <KeyboardKey v-for="key in paletteKeys" :key="key">{{ key }}</KeyboardKey>
                        </span>
                    </button>
                </div>

                <nav aria-label="Navegação principal" class="flex flex-col gap-0.5 px-3 py-2">
                    <Link
                        v-for="item in destinations"
                        :key="item.href"
                        :href="item.href"
                        :aria-current="isCurrent(item.href, page.url) ? 'page' : undefined"
                        class="group flex h-8 items-center gap-2.5 rounded-md px-2.5 transition-colors duration-100 active:bg-selected"
                        :class="
                            isCurrent(item.href, page.url)
                                ? 'bg-selected font-medium text-fg'
                                : 'text-fg-muted hover:bg-selected/60 hover:text-fg'
                        "
                    >
                        <component
                            :is="item.icon"
                            :class="
                                isCurrent(item.href, page.url)
                                    ? 'text-accent'
                                    : 'text-fg-subtle group-hover:text-fg-muted'
                            "
                        />
                        {{ item.label }}
                    </Link>
                </nav>

                <div class="mt-auto flex flex-col gap-0.5 border-t border-border p-3">
                    <button
                        type="button"
                        class="group flex h-8 items-center gap-2.5 rounded-md px-2.5 text-fg-muted transition-colors duration-100 hover:bg-selected/60 hover:text-fg active:bg-selected"
                        @click="isAppearanceOpen = true"
                    >
                        <Palette class="text-fg-subtle group-hover:text-fg-muted" />
                        Aparência
                    </button>
                    <button
                        type="button"
                        class="group flex h-8 items-center gap-2.5 rounded-md px-2.5 text-fg-muted transition-colors duration-100 hover:bg-selected/60 hover:text-fg active:bg-selected"
                        @click="help.toggle"
                    >
                        <Keyboard class="text-fg-subtle group-hover:text-fg-muted" />
                        Atalhos
                        <KeyboardKey class="ml-auto">?</KeyboardKey>
                    </button>
                </div>
            </div>
        </aside>

        <!-- Fades in only after the sidebar finishes closing and hides at once when it reopens, so it never covers it... -->
        <div
            class="invisible fixed top-3 left-3 z-10 opacity-0 transition-[opacity,visibility] duration-0 sidebar-closed:visible sidebar-closed:opacity-100 sidebar-closed:delay-[calc(var(--spring-smooth-time)*0.8)] sidebar-closed:duration-150"
        >
            <BaseButton
                ref="openButton"
                variant="secondary"
                size="icon"
                class="bg-raised/75! shadow-md backdrop-blur-xl backdrop-saturate-150"
                aria-label="Abrir a barra lateral"
                aria-controls="sidebar"
                :aria-expanded="sidebar.isOpen.value"
                :title="`Abrir a barra lateral (${sidebarHint})`"
                @click="toggleSidebarFromButton"
            >
                <PanelLeftOpen />
            </BaseButton>
        </div>

        <main class="min-w-0 flex-1 transition-[padding] spring-smooth sidebar-closed:pl-12">
            <slot />
        </main>

        <ShortcutsDialog />
        <AppearanceDialog v-model:open="isAppearanceOpen" />
        <CommandPalette v-model:open="isPaletteOpen" />
    </div>
</template>
