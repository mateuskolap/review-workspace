import { Head } from '@inertiajs/react';

import PageHeader from '@/components/PageHeader';
import RepositoryForm from '@/components/RepositoryForm';

export default function Create() {
    return (
        <>
            <Head title="Cadastrar repositório" />

            <PageHeader
                title="Cadastrar repositório"
                description="Informe a pasta de um repositório git local. O nome e a branch padrão são sugeridos a partir dela."
            />

            <div className="mx-auto w-full max-w-5xl px-8 py-8">
                <div className="max-w-2xl">
                    <RepositoryForm />
                </div>
            </div>
        </>
    );
}
