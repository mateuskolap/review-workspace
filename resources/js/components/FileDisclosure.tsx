import { ChevronRight } from 'lucide-react';

import FilePath from '@/components/FilePath';

interface Props {
    files: string[];
    /** What to say after a file's name, when there is something to say about it. */
    noteOf?: (path: string) => string | null;
}

/** A list of files a click away, under a notice that counts them. */
export default function FileDisclosure({ files, noteOf }: Props) {
    return (
        <details className="group mt-2">
            <summary className="flex w-fit cursor-pointer list-none items-center gap-1 rounded-sm text-fg-muted hover:text-fg [&::-webkit-details-marker]:hidden">
                <ChevronRight className="transition-transform group-open:rotate-90" aria-hidden="true" />
                <span className="group-open:hidden">Ver os arquivos</span>
                <span className="hidden group-open:inline">Ocultar os arquivos</span>
            </summary>
            <ul className="mt-2 flex flex-col gap-1 pl-5">
                {files.map((path) => {
                    const note = noteOf?.(path);

                    return (
                        <li key={path} className="font-mono text-code break-all">
                            <FilePath path={path} />
                            {note && <span className="font-sans text-sm text-fg-muted"> ({note})</span>}
                        </li>
                    );
                })}
            </ul>
        </details>
    );
}
