import { Head, Link } from '@inertiajs/react';
import { ArrowRight, FolderGit2, ListChecks } from 'lucide-react';

import { cx } from '@/classes';
import { pressable } from '@/components/GroupedList';
import IconTile from '@/components/IconTile';
import KeyboardKey from '@/components/KeyboardKey';
import PageHeader from '@/components/PageHeader';

const sections = [
    {
        title: 'Repositórios',
        description: 'Os repositórios git locais cujas mudanças você revisa.',
        href: '/repositories',
        icon: FolderGit2,
    },
    {
        title: 'Revisões',
        description: 'As revisões abertas e concluídas, com o roteiro de cada mudança.',
        href: '/reviews',
        icon: ListChecks,
    },
];

export default function Dashboard() {
    return (
        <>
            <Head title="Início" />

            <PageHeader
                title="Início"
                description="Revisão de código guiada pela sua IA local: um roteiro passo a passo, em ordem de dependência, com a explicação de cada alteração."
            />

            <div className="mx-auto flex w-full max-w-5xl flex-col gap-8 px-8 py-8">
                <div className="grid gap-3 sm:grid-cols-2">
                    {sections.map((section) => (
                        <Link
                            key={section.href}
                            href={section.href}
                            className={cx(
                                'group flex items-start gap-4 rounded-[20px] bg-fill p-5 focus-visible:outline-offset-0',
                                pressable,
                            )}
                        >
                            <IconTile icon={section.icon} size="lg" />
                            <span className="flex flex-1 flex-col gap-1 pt-0.5">
                                <span className="font-semibold text-fg">{section.title}</span>
                                <span className="text-fg-muted">{section.description}</span>
                            </span>
                            <ArrowRight className="mt-1 text-fg-subtle transition-transform duration-200 ease-out group-hover:translate-x-1 group-hover:text-fg-muted" />
                        </Link>
                    ))}
                </div>

                <p className="flex items-center gap-2 text-sm text-fg-subtle">
                    Pressione <KeyboardKey>?</KeyboardKey> para ver os atalhos de teclado.
                </p>
            </div>
        </>
    );
}
