import { Head } from '@inertiajs/react';

import PageHeader from '@/components/PageHeader';
import RepositoryForm from '@/components/RepositoryForm';
import type { Repository } from '@/types/models';

interface Props {
    repository: Repository;
    branches: string[];
}

export default function Edit({ repository, branches }: Props) {
    return (
        <>
            <Head title={`Editar ${repository.name}`} />

            <PageHeader
                title={`Editar ${repository.name}`}
                description="Se a pasta mudou de lugar, informe o novo caminho."
            />

            <div className="mx-auto w-full max-w-5xl px-8 py-8">
                <div className="max-w-2xl">
                    <RepositoryForm repository={repository} branches={branches} />
                </div>
            </div>
        </>
    );
}
