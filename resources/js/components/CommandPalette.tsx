import { router, usePage } from '@inertiajs/react';
import { CornerDownLeft, type LucideIcon, Plus, Search } from 'lucide-react';
import { type KeyboardEvent, useId, useState } from 'react';

import { cx } from '@/classes';
import BaseModal from '@/components/BaseModal';
import KeyboardKey from '@/components/KeyboardKey';
import { useReviewDialog } from '@/hooks/useReviewDialog';
import { hasModifier } from '@/hooks/useShortcuts';
import { destinations, isCurrent } from '@/navigation';
import { search } from '@/search';

interface Props {
    open: boolean;
    onOpenChange: (open: boolean) => void;
}

interface Entry {
    label: string;
    icon: LucideIcon;
    isCurrent: boolean;
    run: () => void;
}

export default function CommandPalette({ open, onOpenChange }: Props) {
    return (
        <BaseModal open={open} onOpenChange={onOpenChange} title="Ir para uma página" bare>
            <Palette close={() => onOpenChange(false)} />
        </BaseModal>
    );
}

/** Mounted only while the palette is open, so each opening starts with an empty query. */
function Palette({ close }: { close: () => void }) {
    const page = usePage();
    const openReviewDialog = useReviewDialog();
    const [query, setQuery] = useState('');
    const [activeIndex, setActiveIndex] = useState(0);
    const listId = useId();

    const entries: Entry[] = [
        ...destinations.map((destination) => ({
            label: destination.label,
            icon: destination.icon,
            isCurrent: isCurrent(destination, page.url),
            run: () => router.visit(destination.href),
        })),
        { label: 'Nova revisão', icon: Plus, isCurrent: false, run: () => openReviewDialog() },
    ];
    const results = search(entries, query, (entry) => entry.label);

    function onKeyDown(event: KeyboardEvent<HTMLInputElement>): void {
        if (event.key === 'ArrowDown') {
            move(1);
        } else if (event.key === 'ArrowUp') {
            move(-1);
        } else if (event.key === 'Enter') {
            select(results[activeIndex]);
        } else if (hasModifier(event) && event.key.toLowerCase() === 'k') {
            close();
        } else {
            return;
        }

        event.preventDefault();
    }

    function move(step: number): void {
        const count = results.length;

        if (count > 0) {
            setActiveIndex((activeIndex + step + count) % count);
        }
    }

    function select(entry: Entry | undefined): void {
        if (!entry) {
            return;
        }

        close();

        if (!entry.isCurrent) {
            entry.run();
        }
    }

    return (
        <>
            <div className="flex items-center gap-3 border-b border-separator px-3">
                <Search className="shrink-0 text-fg-subtle" />
                <input
                    value={query}
                    onChange={(event) => {
                        setQuery(event.target.value);
                        setActiveIndex(0);
                    }}
                    type="text"
                    role="combobox"
                    aria-label="Ir para uma página"
                    aria-autocomplete="list"
                    aria-expanded="true"
                    aria-controls={listId}
                    aria-activedescendant={results.length ? `${listId}-${activeIndex}` : undefined}
                    placeholder="Ir para…"
                    autoComplete="off"
                    spellCheck="false"
                    className="h-12 min-w-0 flex-1 bg-transparent text-lg text-fg outline-none placeholder:text-fg-subtle"
                    onKeyDown={onKeyDown}
                />
                <KeyboardKey>Esc</KeyboardKey>
            </div>

            {results.length ? (
                <ul id={listId} role="listbox" aria-label="Páginas" className="flex flex-col gap-0.5 py-2">
                    {results.map((entry, index) => (
                        <li
                            id={`${listId}-${index}`}
                            key={entry.label}
                            role="option"
                            aria-selected={index === activeIndex}
                            className={cx(
                                'flex h-10 cursor-pointer items-center gap-3 rounded-row px-3 transition-colors duration-100',
                                index === activeIndex ? 'bg-fill-strong text-fg' : 'text-fg-muted',
                            )}
                            onMouseMove={() => setActiveIndex(index)}
                            onClick={() => select(entry)}
                        >
                            <entry.icon className={index === activeIndex ? 'text-accent' : 'text-fg-subtle'} />
                            <span className="flex-1">{entry.label}</span>
                            {entry.isCurrent && <span className="text-xs text-fg-subtle">Página atual</span>}
                            {index === activeIndex && <CornerDownLeft className="size-3.5 text-fg-subtle" />}
                        </li>
                    ))}
                </ul>
            ) : (
                <p className="px-4 py-10 text-center text-sm text-fg-muted">Nenhuma página encontrada.</p>
            )}

            <footer className="flex items-center gap-4 border-t border-separator px-3 pt-3 pb-1 text-xs text-fg-subtle">
                <span className="flex items-center gap-1.5">
                    <KeyboardKey>↑</KeyboardKey>
                    <KeyboardKey>↓</KeyboardKey>
                    navegar
                </span>
                <span className="flex items-center gap-1.5">
                    <KeyboardKey>Enter</KeyboardKey>
                    abrir
                </span>
                <span className="flex items-center gap-1.5">
                    <KeyboardKey>Esc</KeyboardKey>
                    fechar
                </span>
            </footer>
        </>
    );
}
