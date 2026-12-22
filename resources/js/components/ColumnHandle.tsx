import { ResizableHandle } from '@ui-sdk/react/resizable';

interface Props {
    /** What dragging it resizes, for screen readers. */
    label: string;
    /** Puts the columns back to the size they start with. */
    onReset: () => void;
}

/**
 * The line between two columns, which drags to resize them. It stays a hairline and lights up under the pointer; UI
 * SDK's handle answers a few pixels to each side of it, and to the arrow keys while it has the focus.
 */
export default function ColumnHandle({ label, onReset }: Props) {
    return (
        <ResizableHandle
            aria-label={label}
            title="Arraste para redimensionar. Clique duas vezes para voltar ao tamanho original."
            onDoubleClick={onReset}
            className="relative w-px bg-border outline-none before:absolute before:inset-y-0 before:-left-px before:z-10 before:w-[3px] before:bg-accent before:opacity-0 before:transition-opacity before:duration-150 focus-visible:before:opacity-100 data-dragging:before:opacity-100 data-hovering:before:opacity-100"
        />
    );
}
