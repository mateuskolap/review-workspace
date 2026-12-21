import { ArrowRightLeft, FileMinusCorner, FilePen, FilePlusCorner, type LucideIcon, MoveRight } from 'lucide-react';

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
    moved: { label: 'Movido', icon: MoveRight, tone: 'accent' },
};

/** What kind of step it is, in words: the symbol's kind, a generated file, or a block of lines. */
export function kindLabel(step: Step): string {
    if (step.kind === 'generated') {
        return 'Gerado';
    }

    if (step.kind === 'cycle_group') {
        return 'Grupo cíclico';
    }

    if (step.kind === 'moved') {
        return 'Movido';
    }

    return step.symbol_kind ? symbols[step.symbol_kind] : 'Bloco';
}

/** Whether the step comes collapsed, with nothing to review in its lines: a generated file, or a symbol that only moved. */
export function isCollapsed(step: Step): boolean {
    return step.kind === 'generated' || step.kind === 'moved';
}

/** Where a symbol that moved without changes went, in one sentence: "movido de X para Y, sem alteração". */
export function movedSummary(step: Step): string {
    const verb = step.change_type === 'renamed' ? 'Renomeado' : 'Movido';
    const { previous_symbol_name: oldName, previous_file_path: oldFile, symbol_name: name, file_path: file } = step;

    if (oldName && oldFile) {
        return `${verb} de ${oldName} (${oldFile}) para ${name} (${file}), sem alteração.`;
    }

    if (oldName) {
        return `${verb} de ${oldName} para ${name}, sem alteração.`;
    }

    if (oldFile) {
        return `Movido de ${oldFile} para ${file}, sem alteração.`;
    }

    return `Mudou de lugar em ${file}, sem alteração.`;
}

/** The steps a step uses, in script order. */
export function dependenciesOf(step: Step, steps: Step[], dependencies: Dependencies): Step[] {
    const used = new Set(dependencies[step.id] ?? []);

    return steps.filter((candidate) => used.has(candidate.id));
}

export function plural(count: number, singular: string, pluralForm: string): string {
    return `${count} ${count === 1 ? singular : pluralForm}`;
}
