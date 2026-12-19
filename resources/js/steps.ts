import { ArrowRightLeft, FileMinusCorner, FilePen, FilePlusCorner, type LucideIcon } from 'lucide-react';

import type { PillTone } from '@/components/Pill';
import type { ChangeType, Dependencies, Step, SymbolKind } from '@/types/models';

const symbols: Record<SymbolKind, string> = {
    function: 'Função',
    method: 'Método',
    struct: 'Struct',
    enum: 'Enum',
    trait: 'Trait',
    impl: 'Impl',
    module: 'Módulo',
    class: 'Classe',
    interface: 'Interface',
    type_alias: 'Tipo',
    test: 'Teste',
    test_group: 'Grupo de testes',
    computed: 'Computed',
    watcher: 'Watch',
    props: 'Props',
    emits: 'Emits',
    composable: 'Composable',
    vue_template: 'Template',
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

    if (step.kind === 'cycle_group') {
        return 'Grupo cíclico';
    }

    return step.symbol_kind ? symbols[step.symbol_kind] : 'Bloco';
}

/** The steps a step uses, in script order. */
export function dependenciesOf(step: Step, steps: Step[], dependencies: Dependencies): Step[] {
    const used = new Set(dependencies[step.id] ?? []);

    return steps.filter((candidate) => used.has(candidate.id));
}

export function plural(count: number, singular: string, pluralForm: string): string {
    return `${count} ${count === 1 ? singular : pluralForm}`;
}
