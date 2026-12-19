import { Head, Link } from '@inertiajs/react';
import { ArrowLeft } from 'lucide-react';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

const messages: Record<number, string> = {
    403: 'Você não tem acesso a esta página.',
    404: 'Página não encontrada.',
    419: 'A página expirou. Recarregue e tente de novo.',
    500: 'Algo deu errado no servidor.',
    503: 'O serviço está indisponível no momento.',
};

export default function ErrorPage({ error }: Props) {
    return (
        <>
            <Head title={String(error.status)} />

            <div className="flex min-h-screen flex-col items-center justify-center gap-6 px-6">
                <main className="flex items-center gap-4 text-fg-muted">
                    <span className="border-r border-border-strong pr-4 font-mono text-lg font-medium text-fg">
                        {error.status}
                    </span>
                    <p className="text-sm">{messages[error.status] ?? error.message}</p>
                </main>
                <Link href="/" className="flex items-center gap-1.5 text-sm text-accent hover:text-accent-hover">
                    <ArrowLeft className="size-3.5" />
                    Voltar ao início
                </Link>
            </div>
        </>
    );
}
