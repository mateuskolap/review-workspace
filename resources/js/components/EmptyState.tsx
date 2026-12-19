import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';

import IconTile from '@/components/IconTile';

interface Props {
    title: string;
    description?: string;
    icon?: LucideIcon;
    children?: ReactNode;
}

export default function EmptyState({ title, description, icon: Icon, children }: Props) {
    return (
        <div className="flex flex-col items-center justify-center gap-3 rounded-[20px] bg-fill px-6 py-16 text-center">
            {Icon && <IconTile icon={Icon} size="lg" />}
            <div className="flex flex-col gap-1">
                <p className="font-medium text-fg">{title}</p>
                {description && <p className="max-w-sm text-sm text-fg-muted">{description}</p>}
            </div>
            {children && <div className="mt-2">{children}</div>}
        </div>
    );
}
