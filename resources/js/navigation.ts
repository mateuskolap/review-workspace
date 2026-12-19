import { FolderGit2, House, ListChecks } from '@lucide/vue';
import type { Component } from 'vue';

export interface Destination {
    label: string;
    href: string;
    icon: Component;
}

/** The panel's pages, listed by the sidebar and by the Ctrl+K palette. */
export const destinations: Destination[] = [
    { label: 'Início', href: '/', icon: House },
    { label: 'Repositórios', href: '/repositories', icon: FolderGit2 },
    { label: 'Revisões', href: '/reviews', icon: ListChecks },
];

export function isCurrent(href: string, url: string): boolean {
    const path = url.split('?')[0];

    return href === '/' ? path === '/' : path === href || path.startsWith(`${href}/`);
}
