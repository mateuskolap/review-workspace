import { ArrowRightLeft, FileMinusCorner, FilePen, FilePlusCorner, type LucideIcon } from 'lucide-react';

import type { PillTone } from '@/components/Pill';
import type { ChangeType, Step, SymbolKind } from '@/types/models';

const symbols: Record<SymbolKind, string> = {
    function: 'Função',
    method: 'Método',
    struct: 'Struct',
    enum: 'Enum',
    trait: 'Trait',
    impl: 'Impl',
    module: 'Módulo',
};

// Each change type pairs an icon with the tone of its pill.
export const changeTypes: Record<ChangeType, { label: string; icon: LucideIcon; tone: PillTone }> = {
    added: { label: 'Novo', icon: FilePlusCorner, tone: 'success' },
    modified: { label: 'Alterado', icon: FilePen, tone: 'neutral' },
    deleted: { label: 'Removido', icon: FileMinusCorner, tone: 'danger' },
    renamed: { label: 'Renomeado', icon: ArrowRightLeft, tone: 'accent' },
};

/** What kind of step it is, in words: the symbol's kind, a generated file, or a block of lines. */
export function kindLabel(step: Step): string {
    if (step.kind === 'generated') {
        return 'Gerado';
    }

    return step.symbol_kind ? symbols[step.symbol_kind] : 'Bloco';
}

export function plural(count: number, singular: string, pluralForm: string): string {
    return `${count} ${count === 1 ? singular : pluralForm}`;
}
