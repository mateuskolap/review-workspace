<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';

import KeyboardKey from '@/components/KeyboardKey.vue';
import ShortcutsDialog from '@/components/ShortcutsDialog.vue';
import { useShortcuts, useShortcutsHelp } from '@/composables/useShortcuts';

const page = usePage();
const help = useShortcutsHelp();

const navigation = [
    { label: 'Início', href: '/' },
    { label: 'Repositórios', href: '/repositories' },
    { label: 'Revisões', href: '/reviews' },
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
            <Link href="/" class="px-5 py-4 font-mono text-sm font-semibold tracking-tight text-fg">
                {{ page.props.name }}
            </Link>

            <nav aria-label="Navegação principal" class="flex flex-col gap-0.5 px-3">
                <Link
                    v-for="item in navigation"
                    :key="item.href"
                    :href="item.href"
                    :aria-current="isCurrent(item.href) ? 'page' : undefined"
                    class="rounded-md px-2 py-1.5 text-sm transition-colors"
                    :class="
                        isCurrent(item.href)
                            ? 'bg-accent-soft font-medium text-fg'
                            : 'text-fg-muted hover:bg-raised hover:text-fg'
                    "
                >
                    {{ item.label }}
                </Link>
            </nav>

            <div class="mt-auto border-t border-border p-3">
                <button
                    type="button"
                    class="flex w-full items-center justify-between rounded-md px-2 py-1.5 text-sm text-fg-muted transition-colors hover:bg-raised hover:text-fg"
                    @click="help.toggle"
                >
                    Atalhos
                    <KeyboardKey>?</KeyboardKey>
                </button>
            </div>
        </aside>

        <main class="min-w-0 flex-1">
            <slot />
        </main>

        <ShortcutsDialog />
    </div>
</template>
