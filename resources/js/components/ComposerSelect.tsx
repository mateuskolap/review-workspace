import {
    Select,
    SelectContent,
    SelectItem,
    SelectItemIndicator,
    SelectList,
    SelectTrigger,
} from '@ui-sdk/react/select';
import { Check, ChevronDown, type LucideIcon } from 'lucide-react';
import { useRef } from 'react';

import KeyboardKey from '@/components/KeyboardKey';

interface Option<T extends string> {
    value: T;
    label: string;
    icon?: LucideIcon;
    /** What picking it means, under its label in the list. */
    description?: string;
    /** The shortcut that picks it too. */
    shortcut?: string;
}

interface Props<T extends string> {
    /** Names the choice for screen readers and on hover, as the button only shows what is picked. */
    label: string;
    options: Option<T>[];
    value: T;
    onChange: (value: T) => void;
    /** Once the list closes after a pick, to send the focus back to the question. */
    onPicked: () => void;
}

/** A quiet choice for the foot of the chat's composer: only text until the pointer finds it, and a list that opens over it. */
export default function ComposerSelect<T extends string>({ label, options, value, onChange, onPicked }: Props<T>) {
    const picked = options.find((option) => option.value === value);
    const Icon = picked?.icon;
    const hasPicked = useRef(false);

    return (
        <Select<T>
            value={value}
            onValueChange={(next) => {
                if (next !== null) {
                    hasPicked.current = true;
                    onChange(next);
                }
            }}
            onOpenChangeComplete={(open) => {
                if (!open && hasPicked.current) {
                    onPicked();
                }

                hasPicked.current = false;
            }}
        >
            <SelectTrigger
                aria-label={`${label}: ${picked?.label ?? ''}`}
                title={label}
                className="springy flex h-8 min-w-0 cursor-pointer items-center gap-1 rounded-full px-2 text-sm font-medium text-fg-muted select-none hover:bg-fill-hover hover:text-fg aria-expanded:bg-fill-hover aria-expanded:text-fg [&_svg]:size-3.5 [&_svg]:shrink-0"
            >
                {Icon && <Icon aria-hidden="true" />}
                <span className="truncate">{picked?.label}</span>
                <ChevronDown className="text-fg-subtle" aria-hidden="true" />
            </SelectTrigger>

            <SelectContent
                side="top"
                align="start"
                sideOffset={8}
                className="menu-surface max-w-[min(20rem,90vw)] min-w-44"
            >
                <SelectList className="max-h-72 overflow-y-auto rounded-row outline-none">
                    {options.map(({ value: option, label: name, icon: OptionIcon, description, shortcut }) => (
                        <SelectItem key={option} value={option} label={name} className="menu-item">
                            {OptionIcon && <OptionIcon className="text-fg-muted" aria-hidden="true" />}
                            <span className="flex min-w-0 flex-1 flex-col">
                                <span className="truncate">{name}</span>
                                {description && <span className="text-sm text-fg-muted">{description}</span>}
                            </span>
                            <SelectItemIndicator>
                                <Check className="text-accent" aria-hidden="true" />
                            </SelectItemIndicator>
                            {shortcut && <KeyboardKey className="text-fg-muted">{shortcut}</KeyboardKey>}
                        </SelectItem>
                    ))}
                </SelectList>
            </SelectContent>
        </Select>
    );
}
