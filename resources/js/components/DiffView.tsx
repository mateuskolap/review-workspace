import { Fragment, memo, useEffect, useMemo, useRef, useState } from 'react';

import { type DiffHunk, type DiffLine, highlight, languageOf, parseDiff, splitFiles } from '@/highlight';
import type { FileView } from '@/types/models';

interface Props {
    diff: string;
    /** The files the step changes, whole; without them only the diff shows. */
    files?: FileView[] | null;
    filePath: string;
    /** The language the analysis read the file as; without it the file extension decides. */
    language: string | null;
    /**
     * Fills the height it is given, as over the whole screen: a single whole file scrolls inside it. Otherwise that
     * file takes the height it needs, up to what its parent, a flex column, has left.
     */
    fill?: boolean;
}

const rows: Record<DiffLine['kind'], string> = {
    context: '',
    added: 'bg-success/10',
    removed: 'bg-danger/10',
    note: 'text-fg-muted italic',
};

const signs: Record<DiffLine['kind'], string> = { context: ' ', added: '+', removed: '−', note: '' };

/** Memoized, as a long file is costly to draw and most of what changes on the page is outside it. */
export default memo(function DiffView({ diff, files: whole, filePath, language, fill = false }: Props) {
    if (whole && whole.length > 0) {
        return whole.length === 1 ? (
            <WholeFile file={whole[0]} language={language} scroll={fill ? 'fill' : 'fit'} />
        ) : (
            <div className="flex flex-col gap-5">
                {whole.map((file) => (
                    <section key={file.path} className="flex flex-col gap-2">
                        <h3 className="font-mono text-code break-all text-fg-muted">{file.path}</h3>
                        <WholeFile file={file} language={null} scroll="bounded" />
                    </section>
                ))}
            </div>
        );
    }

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
});

function DiffBlock({ diff, filePath, language }: Props) {
    const hunks = useMemo(() => parseDiff(diff), [diff]);

    return <CodeBlock hunks={hunks} filePath={filePath} language={language} />;
}

/** The whole file as one stretch of code, in a box of its own that opens on the step's first changed line. */
function WholeFile({ file, language, scroll }: { file: FileView; language: string | null; scroll: Scroll }) {
    const hunks = useMemo<DiffHunk[]>(
        () => [
            {
                header: '',
                lines: file.lines.map((line) => ({
                    kind: line.kind,
                    oldNumber: line.old_number,
                    newNumber: line.new_number,
                    text: line.text,
                })),
            },
        ],
        [file],
    );

    return <CodeBlock hunks={hunks} filePath={file.path} language={language} scroll={scroll} />;
}

interface CodeBlockProps {
    hunks: DiffHunk[];
    filePath: string;
    language: string | null;
    /**
     * A whole file scrolls inside its box, so the step's header and decisions stay in view. Without it the box grows
     * with the code.
     */
    scroll?: Scroll;
}

type Scroll = keyof typeof scrolls;

const scrolls = {
    /** One of several files, each about as tall as the screen allows. */
    bounded: 'max-h-[calc(100dvh-20rem)] overflow-y-auto',
    /** The only file, which gives way to whatever else the column shows. */
    fit: 'min-h-0 overflow-y-auto',
    /** Over the whole screen. */
    fill: 'h-full overflow-y-auto',
};

function CodeBlock({ hunks: plain, filePath, language, scroll }: CodeBlockProps) {
    const [highlighted, setHighlighted] = useState<{ plain: DiffHunk[]; hunks: DiffHunk[] } | null>(null);
    const box = useRef<HTMLDivElement>(null);

    // The plain text shows at once; the highlighted tokens replace it as soon as the grammar is ready...
    useEffect(() => {
        let isCurrent = true;

        highlight(plain, language ?? languageOf(filePath))
            .then((hunks) => isCurrent && setHighlighted({ plain, hunks }))
            // A grammar that fails to load only costs the colors; the code stays readable...
            .catch(() => undefined);

        return () => {
            isCurrent = false;
        };
    }, [plain, filePath, language]);

    // A whole file opens on the step's first change, a little below the top of the box, with code above it to read...
    useEffect(() => {
        const element = box.current;
        const change = element?.querySelector<HTMLElement>('[data-change]');

        if (scroll && element && change) {
            element.scrollTop = change.offsetTop - element.clientHeight / 4;
        }
    }, [plain, scroll]);

    const hunks = highlighted?.plain === plain ? highlighted.hunks : plain;

    return (
        <div
            ref={box}
            data-code-box=""
            className={`relative overflow-x-auto rounded-card border border-panel-border bg-raised font-mono text-code ${scroll ? scrolls[scroll] : ''}`}
        >
            <div className="min-w-max py-2">
                {hunks.map((hunk, hunkIndex) => (
                    <Fragment key={hunkIndex}>
                        {hunk.header && (
                            <div className="mt-2 border-y border-border bg-surface px-4 py-1 text-fg-muted first:mt-0 first:border-t-0">
                                {hunk.header}
                            </div>
                        )}
                        {hunk.lines.map((line, lineIndex) => (
                            <div
                                key={lineIndex}
                                data-change={line.kind === 'added' || line.kind === 'removed' ? '' : undefined}
                                className={`flex ${rows[line.kind]}`}
                            >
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
