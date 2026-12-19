import { Link, usePage } from '@inertiajs/react';
import { GitCompareArrows, Keyboard, Palette, PanelLeftClose, PanelLeftOpen, Search } from 'lucide-react';
import { type ReactNode, useRef, useState } from 'react';

import { cx } from '@/classes';
import AppearanceDialog from '@/components/AppearanceDialog';
import BaseButton from '@/components/BaseButton';
import CommandPalette from '@/components/CommandPalette';
import KeyboardKey from '@/components/KeyboardKey';
import { GlassToaster } from '@/components/liquid-glass/glass-toast';
import ShortcutsDialog from '@/components/ShortcutsDialog';
import { useShortcutKeys, useShortcuts } from '@/hooks/useShortcuts';
import { useSidebar } from '@/hooks/useSidebar';
import { destinations, isCurrent } from '@/navigation';

const paletteKey = { key: 'k', mod: true };
const sidebarKey = { key: 'b', mod: true };

export default function AppLayout({ children }: { children: ReactNode }) {
    const page = usePage();
    const sidebar = useSidebar();
    const [isAppearanceOpen, setAppearanceOpen] = useState(false);
    const [isPaletteOpen, setPaletteOpen] = useState(false);
    const [isHelpOpen, setHelpOpen] = useState(false);
    const openButton = useRef<HTMLButtonElement>(null);
    const closeButton = useRef<HTMLButtonElement>(null);

    const paletteKeys = useShortcutKeys(paletteKey);
    const sidebarHint = useShortcutKeys(sidebarKey).join('+');

    useShortcuts([
        { ...paletteKey, description: 'Ir para uma página', handler: () => setPaletteOpen((open) => !open) },
        { ...sidebarKey, description: 'Abrir ou fechar a barra lateral', handler: sidebar.toggle },
        { key: '?', description: 'Mostrar os atalhos', handler: () => setHelpOpen((open) => !open) },
    ]);

    /** Toggles from a button and hands focus to the button that takes its place, once it shows up. */
    function toggleSidebarFromButton(): void {
        sidebar.toggle();
        requestAnimationFrame(() => {
            const target = sidebar.isOpen ? openButton.current : closeButton.current;

            if (target) {
                focusWhenVisible(target);
            }
        });
    }

    return (
        <div className="flex min-h-screen">
            <aside
                id="sidebar"
                className="sticky top-0 h-screen w-60 shrink-0 overflow-hidden border-r border-border bg-surface transition-[width,visibility] duration-200 ease-out sidebar-closed:invisible sidebar-closed:w-0 sidebar-closed:border-r-0"
            >
                <div className="flex h-full w-60 flex-col">
                    <div className="flex items-center justify-between gap-2 pt-4 pr-3 pb-3 pl-5">
                        <Link href="/" className="flex min-w-0 items-center gap-2.5">
                            <span className="flex size-7 shrink-0 items-center justify-center rounded-lg bg-accent text-accent-fg">
                                <GitCompareArrows className="size-4" />
                            </span>
                            <span className="truncate font-semibold tracking-tight text-fg">{page.props.name}</span>
                        </Link>
                        <BaseButton
                            ref={closeButton}
                            variant="ghost"
                            size="sm"
                            icon={<PanelLeftClose />}
                            aria-label="Fechar a barra lateral"
                            aria-controls="sidebar"
                            aria-expanded={sidebar.isOpen}
                            title={`Fechar a barra lateral (${sidebarHint})`}
                            onClick={toggleSidebarFromButton}
                        />
                    </div>

                    <div className="px-3 pb-2">
                        <BaseButton
                            variant="secondary"
                            size="sm"
                            icon={<Search />}
                            className="w-full justify-start text-fg-muted"
                            onClick={() => setPaletteOpen(true)}
                        >
                            Ir para…
                            <span className="ml-auto flex items-center gap-0.5">
                                {paletteKeys.map((key) => (
                                    <KeyboardKey key={key}>{key}</KeyboardKey>
                                ))}
                            </span>
                        </BaseButton>
                    </div>

                    <nav aria-label="Navegação principal" className="flex flex-col gap-0.5 px-3 py-2">
                        {destinations.map((item) => {
                            const current = isCurrent(item.href, page.url);

                            return (
                                <Link
                                    key={item.href}
                                    href={item.href}
                                    aria-current={current ? 'page' : undefined}
                                    className={cx(
                                        'group flex h-8 items-center gap-2.5 rounded-md px-2.5 transition-colors duration-150',
                                        current
                                            ? 'bg-selected font-medium text-fg'
                                            : 'text-fg-muted hover:bg-selected/60 hover:text-fg',
                                    )}
                                >
                                    <item.icon
                                        className={current ? 'text-accent' : 'text-fg-subtle group-hover:text-fg-muted'}
                                    />
                                    {item.label}
                                </Link>
                            );
                        })}
                    </nav>

                    <div className="mt-auto flex flex-col gap-0.5 border-t border-border p-3">
                        <button
                            type="button"
                            className="group flex h-8 items-center gap-2.5 rounded-md px-2.5 text-fg-muted transition-colors duration-150 hover:bg-selected/60 hover:text-fg"
                            onClick={() => setAppearanceOpen(true)}
                        >
                            <Palette className="text-fg-subtle group-hover:text-fg-muted" />
                            Aparência
                        </button>
                        <button
                            type="button"
                            className="group flex h-8 items-center gap-2.5 rounded-md px-2.5 text-fg-muted transition-colors duration-150 hover:bg-selected/60 hover:text-fg"
                            onClick={() => setHelpOpen((open) => !open)}
                        >
                            <Keyboard className="text-fg-subtle group-hover:text-fg-muted" />
                            Atalhos
                            <KeyboardKey className="ml-auto">?</KeyboardKey>
                        </button>
                    </div>
                </div>
            </aside>

            {/* Fades in only after the sidebar finishes closing and hides at once when it reopens, so it never covers it... */}
            <div className="invisible fixed top-3 left-3 z-10 opacity-0 transition-[opacity,visibility] duration-0 sidebar-closed:visible sidebar-closed:opacity-100 sidebar-closed:delay-200 sidebar-closed:duration-150">
                <BaseButton
                    ref={openButton}
                    variant="secondary"
                    size="sm"
                    icon={<PanelLeftOpen />}
                    aria-label="Abrir a barra lateral"
                    aria-controls="sidebar"
                    aria-expanded={sidebar.isOpen}
                    title={`Abrir a barra lateral (${sidebarHint})`}
                    onClick={toggleSidebarFromButton}
                />
            </div>

            <main className="min-w-0 flex-1 transition-[padding] duration-200 ease-out sidebar-closed:pl-12">
                {children}
            </main>

            <ShortcutsDialog open={isHelpOpen} onOpenChange={setHelpOpen} />
            <AppearanceDialog open={isAppearanceOpen} onOpenChange={setAppearanceOpen} />
            <CommandPalette open={isPaletteOpen} onOpenChange={setPaletteOpen} />
            <GlassToaster
                side="bottom"
                align="center"
                aria-label="Avisos"
                title="Avisos"
                labels={{ less: 'Mostrar menos', clear: 'Limpar' }}
            />
        </div>
    );
}

/** Both buttons appear through a transition, and a hidden element can't take focus, so wait a few frames for it. */
function focusWhenVisible(element: HTMLElement, frames = 60): void {
    if (element.checkVisibility({ visibilityProperty: true })) {
        element.focus();
    } else if (frames > 0) {
        requestAnimationFrame(() => focusWhenVisible(element, frames - 1));
    }
}
