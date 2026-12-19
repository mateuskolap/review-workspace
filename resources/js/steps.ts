import { ArrowRightLeft, FileMinusCorner, FilePen, FilePlusCorner } from '@lucide/vue';
import type { Component } from 'vue';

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

// Each change type pairs an icon with a soft tint: the side stripe, the badge, and the row wash share it.
export const changeTypes: Record<ChangeType, { label: string; icon: Component; row: string; badge: string }> = {
    added: {
        label: 'Novo',
        icon: FilePlusCorner,
        row: 'border-l-success bg-success/5 hover:bg-success/10',
        badge: 'border-success/40 bg-success/10 text-success',
    },
    modified: {
        label: 'Alterado',
        icon: FilePen,
        row: 'border-l-border-strong hover:bg-selected/60',
        badge: 'border-border-strong bg-selected text-fg-muted',
    },
    deleted: {
        label: 'Removido',
        icon: FileMinusCorner,
        row: 'border-l-danger bg-danger/5 hover:bg-danger/10',
        badge: 'border-danger/40 bg-danger/10 text-danger',
    },
    renamed: {
        label: 'Renomeado',
        icon: ArrowRightLeft,
        row: 'border-l-accent bg-accent-soft/40 hover:bg-accent-soft/70',
        badge: 'border-accent/40 bg-accent-soft text-accent',
    },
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
