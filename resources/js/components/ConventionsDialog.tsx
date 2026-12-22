import { useHttp } from '@inertiajs/react';
import { BookOpen, CircleAlert } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { cx } from '@/classes';
import BaseModal, { BaseModalClose } from '@/components/BaseModal';
import EmptyState from '@/components/EmptyState';
import Markdown from '@/components/Markdown';
import Pill from '@/components/Pill';
import Working from '@/components/Working';
import { pressable } from '@/components/GroupedList';
import { useArrival } from '@/hooks/useArrival';
import type { Convention } from '@/types/models';

interface Props {
    reviewId: number;
    open: boolean;
    onOpenChange: (open: boolean) => void;
    /** The document to open at; the first one when null. */
    path?: string | null;
    /** The paths of the documents that apply to the step on the screen, listed first. */
    applied?: string[];
    /** The branch they are read from, in a review of a patch; without it, they come from the commit under review. */
    branch?: string | null;
}

const kinds: Record<Convention['kind'], string> = {
    instructions: 'Instruções',
    skill: 'Skill',
    command: 'Comando',
};

/** The conventions of the reviewed repository, to read: its instructions, skills and commands, as they are in the commit. */
export default function ConventionsDialog({
    reviewId,
    open,
    onOpenChange,
    path = null,
    applied = [],
    branch = null,
}: Props) {
    const reading = useHttp<Record<string, never>, Convention[]>({});
    const [conventions, setConventions] = useState<Convention[] | null>(null);
    const [hasFailed, setFailed] = useState(false);
    const [pickedPath, setPickedPath] = useState<string | null>(null);
    const text = useRef<HTMLElement>(null);

    useEffect(() => {
        if (open) {
            setPickedPath(path);
            void read();
        }
        // oxlint-disable-next-line react-hooks/exhaustive-deps -- starts over only when the dialog opens
    }, [open, path, reviewId]);

    async function read(): Promise<void> {
        setFailed(false);
        reading.cancel();

        const result = await reading
            .get(`/reviews/${reviewId}/conventions`, { onCancel: () => {} })
            .catch(() => setFailed(true));

        if (result) {
            setConventions(result);
        }
    }

    const applies = (convention: Convention) => applied.includes(convention.path);
    const list = conventions && [
        ...conventions.filter(applies),
        ...conventions.filter((convention) => !applies(convention)),
    ];
    const isArriving = useArrival(open && !list && !hasFailed);
    const picked = list?.find((convention) => convention.path === pickedPath) ?? list?.[0];

    useEffect(() => {
        text.current?.scrollTo({ top: 0 });
    }, [picked?.path]);

    return (
        <BaseModal
            open={open}
            onOpenChange={onOpenChange}
            width="xl"
            scrollable={false}
            title="Skills e convenções"
            description={`O que o repositório revisado pede a quem escreve código nele, como está ${
                branch ? `no último commit da branch ${branch}` : 'no commit da revisão'
            }.`}
            footer={<BaseModalClose>Fechar</BaseModalClose>}
        >
            {hasFailed ? (
                <EmptyState
                    icon={CircleAlert}
                    title="Não foi possível ler as convenções"
                    description="Confira se a pasta do repositório ainda existe."
                />
            ) : !list ? (
                <Working
                    card
                    icon={BookOpen}
                    title="Lendo o repositório"
                    description="Buscando as instruções, as skills e os comandos."
                    outline={[
                        ['w-1/4', 'w-full', 'w-11/12', 'w-3/5'],
                        ['w-1/3', 'w-full', 'w-4/5'],
                    ]}
                />
            ) : !picked ? (
                <EmptyState
                    icon={BookOpen}
                    title="Nenhuma convenção encontrada"
                    description="O repositório não tem AGENTS.md, CLAUDE.md, skills nem comandos neste commit."
                />
            ) : (
                <div className="grid h-[min(65dvh,44rem)] grid-cols-[minmax(10rem,17rem)_minmax(0,1fr)] gap-5">
                    <ul
                        aria-label="Documentos"
                        className={cx(
                            'flex flex-col gap-0.5 overflow-y-auto rounded-card bg-fill p-1.5',
                            isArriving && 'arrive',
                        )}
                    >
                        {list.map((convention) => (
                            <li key={convention.path}>
                                <button
                                    type="button"
                                    aria-current={convention === picked}
                                    title={convention.path}
                                    className={cx(
                                        'flex w-full cursor-pointer flex-col items-start gap-1.5 rounded-row px-3 py-2.5 text-left',
                                        pressable,
                                        convention === picked && 'bg-fill-strong hover:bg-fill-strong',
                                    )}
                                    onClick={() => setPickedPath(convention.path)}
                                >
                                    <span className="font-mono text-code font-medium break-all text-fg">
                                        {convention.name}
                                    </span>
                                    <span className="flex flex-wrap items-center gap-x-2 gap-y-1 text-sm text-fg-muted">
                                        {kinds[convention.kind]}
                                        {applies(convention) && <Pill tone="accent">Vale para o passo</Pill>}
                                        {convention.loaded_by_agent && <Pill>Carregada pelo agente</Pill>}
                                    </span>
                                </button>
                            </li>
                        ))}
                    </ul>

                    <article
                        ref={text}
                        tabIndex={0}
                        aria-label={picked.name}
                        className={cx('overflow-y-auto pr-2', isArriving && 'arrive')}
                    >
                        <header className="mb-5 flex flex-col gap-2 border-b border-border pb-4">
                            <p className="font-mono text-code break-all text-fg-muted">{picked.path}</p>
                            {picked.description && <p className="text-fg-muted">{picked.description}</p>}
                            {picked.loaded_by_agent !== null && (
                                <p className="text-sm text-fg-subtle">
                                    {picked.loaded_by_agent
                                        ? 'O agente carregou este documento na sessão.'
                                        : 'O agente não carregou este documento na sessão.'}
                                </p>
                            )}
                        </header>
                        <Markdown text={picked.content} />
                    </article>
                </div>
            )}
        </BaseModal>
    );
}
