import BaseModal from '@/components/BaseModal';
import KeyboardKey from '@/components/KeyboardKey';
import { GlassDialogClose } from '@/components/liquid-glass/glass-dialog';
import { shortcutKeys, useRegisteredShortcuts } from '@/hooks/useShortcuts';

interface Props {
    open: boolean;
    onOpenChange: (open: boolean) => void;
}

export default function ShortcutsDialog({ open, onOpenChange }: Props) {
    const shortcuts = useRegisteredShortcuts();

    return (
        <BaseModal
            open={open}
            onOpenChange={onOpenChange}
            title="Atalhos de teclado"
            description="Os atalhos de uma tecla ficam pausados enquanto você digita em um campo de texto."
            footer={<GlassDialogClose variant="solid">Fechar</GlassDialogClose>}
            onKeyDown={(event) => {
                if (event.key === '?') {
                    event.preventDefault();
                    onOpenChange(false);
                }
            }}
        >
            <ul className="flex flex-col divide-y divide-border">
                {shortcuts.map((shortcut) => (
                    <li key={shortcut.description} className="flex items-center justify-between gap-4 py-2 text-sm">
                        <span className="text-fg-muted">{shortcut.description}</span>
                        <span className="flex items-center gap-1">
                            {shortcutKeys(shortcut).map((key) => (
                                <KeyboardKey key={key}>{key}</KeyboardKey>
                            ))}
                        </span>
                    </li>
                ))}
            </ul>
        </BaseModal>
    );
}
