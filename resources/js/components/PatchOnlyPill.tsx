import { FileDiff } from 'lucide-react';

import Pill from '@/components/Pill';

/** Says that the review knows only what its patch shows. */
export default function PatchOnlyPill() {
    return (
        <Pill
            tone="accent"
            title="A análise e a IA usam só o que o patch mostra, sem consultar o código do repositório"
        >
            <FileDiff aria-hidden="true" />
            Modo só patch
        </Pill>
    );
}
