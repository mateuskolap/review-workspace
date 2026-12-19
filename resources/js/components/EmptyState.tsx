import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';

interface Props {
    title: string;
    description?: string;
    icon?: LucideIcon;
    children?: ReactNode;
}

export default function EmptyState({ title, description, icon: Icon, children }: Props) {
    return (
        <div className="flex flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-border-strong px-6 py-16 text-center">
            {Icon && (
                <span className="flex size-10 items-center justify-center rounded-full bg-selected text-fg-muted">
                    <Icon className="size-5" />
                </span>
            )}
            <div className="flex flex-col gap-1">
                <p className="font-medium text-fg">{title}</p>
                {description && <p className="max-w-sm text-sm text-fg-muted">{description}</p>}
            </div>
            {children && <div className="mt-2">{children}</div>}
        </div>
    );
}
