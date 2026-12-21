import { FolderGit2, House, ListChecks, Plus, Stethoscope, type LucideIcon } from 'lucide-react';

export interface Destination {
    label: string;
    href: string;
    icon: LucideIcon;
}

/** The panel's pages, listed by the sidebar and by the Ctrl+K palette. */
export const destinations: Destination[] = [
    { label: 'Início', href: '/', icon: House },
    { label: 'Repositórios', href: '/repositories', icon: FolderGit2 },
    { label: 'Revisões', href: '/reviews', icon: ListChecks },
    { label: 'Diagnóstico', href: '/diagnostics', icon: Stethoscope },
];

/** Pages reached only from the Ctrl+K palette, to keep the sidebar to the main sections. */
export const paletteDestinations: Destination[] = [{ label: 'Nova revisão', href: '/reviews/create', icon: Plus }];

export function isCurrent(href: string, url: string): boolean {
    const path = url.split('?')[0];

    return href === '/' ? path === '/' : path === href || path.startsWith(`${href}/`);
}
