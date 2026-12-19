import { Fragment, useEffect, useState } from 'react';

import { type DiffLine, highlight, languageOf, parseDiff, splitFiles } from '@/highlight';

interface Props {
    diff: string;
    filePath: string;
    /** The language the analysis read the file as; without it the file extension decides. */
    language: string | null;
}

const rows: Record<DiffLine['kind'], string> = {
    context: '',
    added: 'bg-success/10',
    removed: 'bg-danger/10',
    note: 'text-fg-muted italic',
};

const signs: Record<DiffLine['kind'], string> = { context: ' ', added: '+', removed: '−', note: '' };

export default function DiffView({ diff, filePath, language }: Props) {
    const files = splitFiles(diff);

    // A diff made of several files, as in a cycle group, shows each one under its own name...
    if (files.length === 1 && files[0].path === null) {
        return <DiffBlock diff={diff} filePath={filePath} language={language} />;
    }

    return (
        <div className="flex flex-col gap-5">
            {files.map((file) => (
                <section key={file.path ?? filePath} className="flex flex-col gap-2">
                    <h3 className="font-mono text-code break-all text-fg-muted">{file.path ?? filePath}</h3>
                    <DiffBlock
                        diff={file.diff}
                        filePath={file.path ?? filePath}
                        language={file.path ? null : language}
                    />
                </section>
            ))}
        </div>
    );
}

function DiffBlock({ diff, filePath, language }: Props) {
    const plain = parseDiff(diff);
    const [highlighted, setHighlighted] = useState<{ diff: string; hunks: typeof plain } | null>(null);

    // The plain text shows at once; the highlighted tokens replace it as soon as the grammar is ready...
    useEffect(() => {
        let isCurrent = true;

        highlight(parseDiff(diff), language ?? languageOf(filePath))
            .then((hunks) => isCurrent && setHighlighted({ diff, hunks }))
            // A grammar that fails to load only costs the colors; the diff stays readable...
            .catch(() => undefined);

        return () => {
            isCurrent = false;
        };
    }, [diff, filePath, language]);

    const hunks = highlighted?.diff === diff ? highlighted.hunks : plain;

    return (
        <div className="overflow-x-auto rounded-2xl border border-border bg-raised font-mono text-code">
            <div className="min-w-max py-2">
                {hunks.map((hunk, hunkIndex) => (
                    <Fragment key={hunkIndex}>
                        {hunk.header && (
                            <div className="mt-2 border-y border-border bg-surface px-4 py-1 text-fg-muted first:mt-0 first:border-t-0">
                                {hunk.header}
                            </div>
                        )}
                        {hunk.lines.map((line, lineIndex) => (
                            <div key={lineIndex} className={`flex ${rows[line.kind]}`}>
                                <span className="w-12 shrink-0 pr-2 text-right text-fg-subtle select-none tabular-nums">
                                    {line.oldNumber}
                                </span>
                                <span className="w-12 shrink-0 pr-2 text-right text-fg-subtle select-none tabular-nums">
                                    {line.newNumber}
                                </span>
                                <span
                                    className={`w-6 shrink-0 text-center select-none ${line.kind === 'added' ? 'text-success' : 'text-danger'}`}
                                    aria-hidden="true"
                                >
                                    {signs[line.kind]}
                                </span>
                                <span className="sr-only">
                                    {line.kind === 'added' ? 'Adicionada:' : line.kind === 'removed' ? 'Removida:' : ''}
                                </span>
                                <code className="pr-4 whitespace-pre">
                                    {line.tokens
                                        ? line.tokens.map((token, tokenIndex) => (
                                              <span key={tokenIndex} className="token" style={token.style}>
                                                  {token.content}
                                              </span>
                                          ))
                                        : line.text}
                                </code>
                            </div>
                        ))}
                    </Fragment>
                ))}
            </div>
        </div>
    );
}
