import { Link, router, usePage } from '@inertiajs/react';
import { GitCompareArrows, Keyboard, Palette, PanelLeftClose, PanelLeftOpen, Search } from 'lucide-react';
import { type MouseEvent, type ReactNode, useCallback, useRef, useState } from 'react';

import AppearanceDialog from '@/components/AppearanceDialog';
import BaseButton from '@/components/BaseButton';
import BaseButtonGroup, { BaseButtonGroupItem } from '@/components/BaseButtonGroup';
import CommandPalette from '@/components/CommandPalette';
import KeyboardKey from '@/components/KeyboardKey';
import { GlassTabs } from '@/components/liquid-glass';
import { GlassToaster } from '@/components/liquid-glass/glass-toast';
import ReviewDialog from '@/components/ReviewDialog';
import ShortcutsDialog from '@/components/ShortcutsDialog';
import { surfaceGlass } from '@/glass';
import { useTheme } from '@/hooks/useAppearance';
import { ReviewDialogContext } from '@/hooks/useReviewDialog';
import { useShortcutKeys, useShortcuts } from '@/hooks/useShortcuts';
import { useSidebar } from '@/hooks/useSidebar';
import { destinations, isCurrent, isWithin } from '@/navigation';

const paletteKey = { key: 'k', mod: true };
const sidebarKey = { key: 'b', mod: true };

export default function AppLayout({ children }: { children: ReactNode }) {
    const page = usePage();
    const sidebar = useSidebar(page.component);
    const theme = useTheme();
    const [isAppearanceOpen, setAppearanceOpen] = useState(false);
    const [isPaletteOpen, setPaletteOpen] = useState(false);
    const [isHelpOpen, setHelpOpen] = useState(false);
    const [isReviewOpen, setReviewOpen] = useState(false);
    const [reviewedRepository, setReviewedRepository] = useState<number | null>(null);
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

    const openReviewDialog = useCallback((repositoryId?: number) => {
        setReviewedRepository(repositoryId ?? null);
        setReviewOpen(true);
    }, []);

    const current = destinations.find((item) => isWithin(item, page.url));

    /** The tabs only answer to another choice, and the one picked is also the way back from the pages under it. */
    function returnToCurrent(event: MouseEvent<HTMLElement>): void {
        const isPicked = (event.target as Element).closest('[aria-checked="true"]') !== null;

        if (isPicked && current && !isCurrent(current, page.url)) {
            router.visit(current.href);
        }
    }

    return (
        <ReviewDialogContext value={openReviewDialog}>
            <div className="flex h-dvh gap-3 overflow-clip p-3 sidebar-closed:gap-0">
                <aside
                    id="sidebar"
                    className="panel w-60 shrink-0 !bg-sidebar overflow-hidden sidebar-closed:invisible sidebar-closed:w-0 sidebar-closed:border-0"
                >
                    <div className="flex h-full w-60 flex-col">
                        <div className="flex items-center justify-between gap-2 pt-3 pr-3 pb-3 pl-4">
                            <Link href="/" className="flex min-w-0 items-center gap-2.5">
                                <span className="flex size-8 shrink-0 items-center justify-center rounded-[10px] bg-accent text-accent-fg">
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

                        <div className="px-3 pb-3">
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

                        {/* The page in view wears the same lens as the tabs, and the lens travels to the next one. */}
                        <nav aria-label="Navegação principal" className="px-3" onClickCapture={returnToCurrent}>
                            <GlassTabs
                                // The lens reads its colours as it starts, so a new theme starts another...
                                key={theme}
                                aria-label="Páginas do painel"
                                orientation="vertical"
                                value={current?.href ?? null}
                                onValueChange={(href) => router.visit(href)}
                                className="w-full !bg-transparent !p-0"
                                highlightClassName="bg-selected"
                                options={destinations.map((item) => ({
                                    value: item.href,
                                    label: (
                                        <span
                                            className={`flex w-48 items-center gap-2.5 font-medium ${item === current ? 'text-fg' : 'text-fg-muted hover:text-fg'}`}
                                        >
                                            <item.icon className="size-4" aria-hidden="true" />
                                            {item.label}
                                        </span>
                                    ),
                                }))}
                            />
                        </nav>

                        <div className="mt-auto p-3">
                            <BaseButtonGroup size="sm" className="w-full text-fg-muted" aria-label="Preferências">
                                <BaseButtonGroupItem className="flex-1" onClick={() => setAppearanceOpen(true)}>
                                    <Palette />
                                    Aparência
                                </BaseButtonGroupItem>
                                <BaseButtonGroupItem
                                    className="flex-1"
                                    title="Atalhos de teclado (?)"
                                    onClick={() => setHelpOpen((open) => !open)}
                                >
                                    <Keyboard />
                                    Atalhos
                                </BaseButtonGroupItem>
                            </BaseButtonGroup>
                        </div>
                    </div>
                </aside>

                {/* Fades in only after the sidebar finishes closing and hides at once when it reopens, so it never covers it. */}
                <div className="invisible fixed top-5 left-5 z-10 opacity-0 transition-[opacity,visibility] duration-0 sidebar-closed:visible sidebar-closed:opacity-100 sidebar-closed:delay-200 sidebar-closed:duration-150">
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

                {/* The content panel scrolls inside itself; scroll-region lets Inertia restore its position on back. */}
                <main
                    scroll-region=""
                    className="panel sidebar-slide relative min-w-0 flex-1 overflow-y-auto sidebar-closed:pl-12"
                >
                    {children}
                </main>

                <ShortcutsDialog open={isHelpOpen} onOpenChange={setHelpOpen} />
                <AppearanceDialog open={isAppearanceOpen} onOpenChange={setAppearanceOpen} />
                <ReviewDialog open={isReviewOpen} onOpenChange={setReviewOpen} repositoryId={reviewedRepository} />
                <CommandPalette open={isPaletteOpen} onOpenChange={setPaletteOpen} />
                <GlassToaster
                    {...surfaceGlass}
                    side="bottom"
                    align="center"
                    aria-label="Avisos"
                    title="Avisos"
                    labels={{ less: 'Mostrar menos', clear: 'Limpar' }}
                />
            </div>
        </ReviewDialogContext>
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
