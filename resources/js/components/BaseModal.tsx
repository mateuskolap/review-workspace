import { X } from 'lucide-react';
import { type KeyboardEvent, type ReactNode, useEffect, useRef } from 'react';

import { cx } from '@/classes';
import BaseButton from '@/components/BaseButton';

interface Props {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    title: string;
    description?: string;
    width?: 'md' | 'lg';
    placement?: 'center' | 'top';
    /** Drops the title bar, for dialogs that lay out their own top, such as the command palette. */
    bare?: boolean;
    onKeyDown?: (event: KeyboardEvent<HTMLDialogElement>) => void;
    children: ReactNode;
}

const widths = { md: 'max-w-lg', lg: 'max-w-2xl' };
const placements = { center: 'm-auto', top: 'mx-auto mt-[12vh]' };

export default function BaseModal({
    open,
    onOpenChange,
    title,
    description,
    width = 'md',
    placement = 'center',
    bare = false,
    onKeyDown,
    children,
}: Props) {
    const dialog = useRef<HTMLDialogElement>(null);

    useEffect(() => {
        const element = dialog.current;

        if (!element || element.open === open) {
            return;
        }

        if (open) {
            element.showModal();
            // Chrome would focus the first button and paint its focus ring, so focus the dialog unless a field asks for it with data-autofocus (React's autoFocus runs before the dialog opens)...
            (element.querySelector<HTMLElement>('[data-autofocus]') ?? element).focus();
        } else {
            element.close();
        }
    }, [open]);

    return (
        <dialog
            ref={dialog}
            tabIndex={-1}
            className={cx(
                'max-h-[85vh] w-[calc(100%-2rem)] flex-col overflow-hidden rounded-xl border border-border bg-raised p-0 text-fg shadow-2xl shadow-black/10 outline-none open:flex open:animate-dialog-in backdrop:bg-backdrop open:backdrop:animate-fade-in',
                widths[width],
                placements[placement],
            )}
            aria-label={title}
            onClose={() => onOpenChange(false)}
            onClick={(event) => event.target === dialog.current && onOpenChange(false)}
            onKeyDown={onKeyDown}
        >
            {!bare && (
                <header className="flex shrink-0 items-start justify-between gap-4 px-6 pt-5 pb-4">
                    <div className="flex flex-col gap-1">
                        <h2 className="text-lg font-semibold tracking-tight">{title}</h2>
                        {description && <p className="text-sm text-fg-muted">{description}</p>}
                    </div>
                    <BaseButton
                        variant="ghost"
                        size="icon"
                        className="-mt-1 -mr-2"
                        aria-label="Fechar"
                        title="Fechar (Esc)"
                        onClick={() => onOpenChange(false)}
                    >
                        <X />
                    </BaseButton>
                </header>
            )}
            <div className={cx('min-h-0 overflow-y-auto', !bare && 'px-6 pb-6')}>{open && children}</div>
        </dialog>
    );
}
