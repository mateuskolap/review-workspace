import { Head, Link } from '@inertiajs/react';
import { ArrowRight, FolderGit2, ListChecks } from 'lucide-react';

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
                <div className="grid gap-4 sm:grid-cols-2">
                    {sections.map((section) => (
                        <Link
                            key={section.href}
                            href={section.href}
                            className="group flex items-start gap-4 rounded-2xl border border-border bg-raised p-5 transition-colors duration-150 hover:border-border-strong"
                        >
                            <span className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-selected text-fg-muted">
                                <section.icon className="size-4.5" />
                            </span>
                            <span className="flex flex-1 flex-col gap-1">
                                <span className="font-semibold text-fg">{section.title}</span>
                                <span className="text-sm text-fg-muted">{section.description}</span>
                            </span>
                            <ArrowRight className="mt-0.5 text-fg-subtle transition-transform duration-150 group-hover:translate-x-0.5 group-hover:text-fg-muted" />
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
