import { FolderGit2, Stethoscope, type LucideIcon } from 'lucide-react';

export interface Destination {
    label: string;
    href: string;
    icon: LucideIcon;
    /** Where the pages reached through it live, when it isn't under its own address. */
    sections?: string[];
}

/** The panel's pages, listed by the sidebar and by the Ctrl+K palette. A review is reached through its repository. */
export const destinations: Destination[] = [
    { label: 'Repositórios', href: '/', icon: FolderGit2, sections: ['/repositories', '/reviews'] },
    { label: 'Diagnóstico', href: '/diagnostics', icon: Stethoscope },
];

/** Whether the page in view is the destination itself. */
export function isCurrent({ href }: Destination, url: string): boolean {
    return pathOf(url) === href;
}

/** Whether the page in view is the destination, or one reached through it. */
export function isWithin(destination: Destination, url: string): boolean {
    return (
        isCurrent(destination, url) || !!destination.sections?.some((section) => pathOf(url).startsWith(`${section}/`))
    );
}

function pathOf(url: string): string {
    return url.split('?')[0];
}
