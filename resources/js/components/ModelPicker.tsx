import { Check, ChevronDown, Cpu } from 'lucide-react';

import { cx } from '@/classes';
import {
    GlassDropdownMenu,
    GlassDropdownMenuContent,
    GlassDropdownMenuItem,
    GlassDropdownMenuTrigger,
} from '@/components/liquid-glass/glass-dropdown-menu';
import type { AgentModel } from '@/types/models';

interface Props {
    models: AgentModel[];
    value: string;
    onChange: (model: string) => void;
    disabled?: boolean;
}

/** The AI model, in a capsule that opens a glass menu with the others. */
export default function ModelPicker({ models, value, onChange, disabled }: Props) {
    const picked = models.find((model) => model.id === value);

    return (
        <GlassDropdownMenu>
            <GlassDropdownMenuTrigger asChild>
                <button
                    type="button"
                    disabled={disabled}
                    title="Modelo da IA"
                    className={cx(
                        'group inline-flex shrink-0 cursor-pointer items-center gap-1.5 rounded-full bg-fill-strong px-2.5 py-0.5 text-sm font-medium text-fg-muted',
                        'transition-[background-color,color,scale] duration-150 hover:bg-accent-soft hover:text-accent aria-expanded:bg-accent-soft aria-expanded:text-accent active:scale-95 motion-reduce:active:scale-100',
                        'disabled:cursor-not-allowed disabled:opacity-50 [&_svg]:size-3.5 [&_svg]:shrink-0',
                    )}
                >
                    <Cpu aria-hidden="true" />
                    <span className="sr-only">Modelo da IA:</span>
                    {picked?.label ?? value}
                    <ChevronDown
                        className="transition-transform duration-200 group-aria-expanded:rotate-180"
                        aria-hidden="true"
                    />
                </button>
            </GlassDropdownMenuTrigger>
            <GlassDropdownMenuContent align="start" aria-label="Modelo da IA" className="!text-fg">
                {models.map((model) => (
                    <GlassDropdownMenuItem key={model.id} onSelect={() => onChange(model.id)}>
                        <span className="flex-1">{model.label}</span>
                        <Check
                            className={cx('size-4 shrink-0', model.id !== value && 'invisible')}
                            aria-hidden="true"
                        />
                    </GlassDropdownMenuItem>
                ))}
            </GlassDropdownMenuContent>
        </GlassDropdownMenu>
    );
}
