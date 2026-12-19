<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { GitCompareArrows, Keyboard, Palette, Search } from '@lucide/vue';
import { onMounted, ref } from 'vue';

import AppearanceDialog from '@/components/AppearanceDialog.vue';
import CommandPalette from '@/components/CommandPalette.vue';
import KeyboardKey from '@/components/KeyboardKey.vue';
import ShortcutsDialog from '@/components/ShortcutsDialog.vue';
import { shortcutKeys, useShortcuts, useShortcutsHelp } from '@/composables/useShortcuts';
import { destinations, isCurrent } from '@/navigation';

const page = usePage();
const help = useShortcutsHelp();
const isAppearanceOpen = ref(false);
const isPaletteOpen = ref(false);

const paletteShortcut = {
    key: 'k',
    mod: true,
    description: 'Ir para uma página',
    handler: () => (isPaletteOpen.value = !isPaletteOpen.value),
};

// The server can't tell ⌘ from Ctrl, so the platform's keys replace the default after hydration...
const paletteKeys = ref(['Ctrl', 'K']);
onMounted(() => (paletteKeys.value = shortcutKeys(paletteShortcut)));

useShortcuts([paletteShortcut, { key: '?', description: 'Mostrar os atalhos', handler: help.toggle }]);
</script>

<template>
    <div class="flex min-h-screen">
        <aside class="sticky top-0 flex h-screen w-60 shrink-0 flex-col border-r border-border bg-surface">
            <Link href="/" class="flex items-center gap-2.5 px-5 pt-5 pb-4">
                <span class="flex size-7 items-center justify-center rounded-lg bg-accent text-accent-fg">
                    <GitCompareArrows class="size-4" />
                </span>
                <span class="font-semibold tracking-tight text-fg">{{ page.props.name }}</span>
            </Link>

            <div class="px-3 pb-2">
                <button
                    type="button"
                    class="flex h-8 w-full items-center gap-2.5 rounded-md border border-border bg-canvas px-2.5 text-fg-subtle transition-colors duration-150 hover:border-border-strong hover:text-fg-muted"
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
                    class="group flex h-8 items-center gap-2.5 rounded-md px-2.5 transition-colors duration-150"
                    :class="
                        isCurrent(item.href, page.url)
                            ? 'bg-selected font-medium text-fg'
                            : 'text-fg-muted hover:bg-selected/60 hover:text-fg'
                    "
                >
                    <component
                        :is="item.icon"
                        :class="
                            isCurrent(item.href, page.url) ? 'text-accent' : 'text-fg-subtle group-hover:text-fg-muted'
                        "
                    />
                    {{ item.label }}
                </Link>
            </nav>

            <div class="mt-auto flex flex-col gap-0.5 border-t border-border p-3">
                <button
                    type="button"
                    class="group flex h-8 items-center gap-2.5 rounded-md px-2.5 text-fg-muted transition-colors duration-150 hover:bg-selected/60 hover:text-fg"
                    @click="isAppearanceOpen = true"
                >
                    <Palette class="text-fg-subtle group-hover:text-fg-muted" />
                    Aparência
                </button>
                <button
                    type="button"
                    class="group flex h-8 items-center gap-2.5 rounded-md px-2.5 text-fg-muted transition-colors duration-150 hover:bg-selected/60 hover:text-fg"
                    @click="help.toggle"
                >
                    <Keyboard class="text-fg-subtle group-hover:text-fg-muted" />
                    Atalhos
                    <KeyboardKey class="ml-auto">?</KeyboardKey>
                </button>
            </div>
        </aside>

        <main class="min-w-0 flex-1">
            <slot />
        </main>

        <ShortcutsDialog />
        <AppearanceDialog v-model:open="isAppearanceOpen" />
        <CommandPalette v-model:open="isPaletteOpen" />
    </div>
</template>
