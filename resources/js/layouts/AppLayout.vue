<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { FolderGit2, GitCompareArrows, House, Keyboard, ListChecks, Palette } from '@lucide/vue';
import { ref } from 'vue';

import AppearanceDialog from '@/components/AppearanceDialog.vue';
import KeyboardKey from '@/components/KeyboardKey.vue';
import ShortcutsDialog from '@/components/ShortcutsDialog.vue';
import { useShortcuts, useShortcutsHelp } from '@/composables/useShortcuts';

const page = usePage();
const help = useShortcutsHelp();
const isAppearanceOpen = ref(false);

const navigation = [
    { label: 'Início', href: '/', icon: House },
    { label: 'Repositórios', href: '/repositories', icon: FolderGit2 },
    { label: 'Revisões', href: '/reviews', icon: ListChecks },
];

useShortcuts([{ key: '?', description: 'Mostrar os atalhos', handler: help.toggle }]);

function isCurrent(href: string): boolean {
    const path = page.url.split('?')[0];

    return href === '/' ? path === '/' : path === href || path.startsWith(`${href}/`);
}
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

            <nav aria-label="Navegação principal" class="flex flex-col gap-0.5 px-3 py-2">
                <Link
                    v-for="item in navigation"
                    :key="item.href"
                    :href="item.href"
                    :aria-current="isCurrent(item.href) ? 'page' : undefined"
                    class="group flex h-8 items-center gap-2.5 rounded-md px-2.5 transition-colors duration-150"
                    :class="
                        isCurrent(item.href)
                            ? 'bg-selected font-medium text-fg'
                            : 'text-fg-muted hover:bg-selected/60 hover:text-fg'
                    "
                >
                    <component
                        :is="item.icon"
                        :class="isCurrent(item.href) ? 'text-accent' : 'text-fg-subtle group-hover:text-fg-muted'"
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
    </div>
</template>
