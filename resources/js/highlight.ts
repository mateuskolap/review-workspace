import type { HighlighterCore } from 'shiki/core';

export interface Token {
    content: string;
    /** Inline style holding the token's color for both themes, as CSS variables. */
    style?: Record<string, string>;
}

export interface DiffLine {
    kind: 'context' | 'added' | 'removed' | 'note';
    oldNumber: number | null;
    newNumber: number | null;
    text: string;
    /** Set once the highlighting finishes; until then the line shows its plain text. */
    tokens?: Token[];
}

export interface DiffHunk {
    header: string;
    lines: DiffLine[];
}

const hunkHeader = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/;

/** Splits a step's unified diff into hunks of numbered lines. */
export function parseDiff(diff: string): DiffHunk[] {
    const hunks: DiffHunk[] = [];
    let hunk: DiffHunk | null = null;
    let oldNumber = 0;
    let newNumber = 0;

    for (const line of diff.split('\n')) {
        const header = hunkHeader.exec(line);

        if (header) {
            hunk = { header: line, lines: [] };
            hunks.push(hunk);
            oldNumber = Number(header[1]);
            newNumber = Number(header[2]);
            continue;
        }

        if (!hunk) {
            // Content without a hunk header, such as the notice of a binary file...
            if (line !== '') {
                hunk = { header: '', lines: [] };
                hunks.push(hunk);
            } else {
                continue;
            }
        }

        const sign = line[0];
        const text = line.slice(1);

        if (sign === '+') {
            hunk.lines.push({ kind: 'added', oldNumber: null, newNumber: newNumber++, text });
        } else if (sign === '-') {
            hunk.lines.push({ kind: 'removed', oldNumber: oldNumber++, newNumber: null, text });
        } else if (sign === ' ') {
            hunk.lines.push({ kind: 'context', oldNumber: oldNumber++, newNumber: newNumber++, text });
        } else if (line !== '') {
            hunk.lines.push({ kind: 'note', oldNumber: null, newNumber: null, text: line.replace(/^\\ /, '') });
        }
    }

    return hunks;
}

export interface DiffFile {
    /** The file the hunks are from, or null when the diff does not say (a step of a single file). */
    path: string | null;
    diff: string;
}

const fileHeader = /^diff --git a\/(.+) b\/\1$/;

/** Splits the diff of a cycle group, which has the hunks of each file under a `diff --git` line, by file. */
export function splitFiles(diff: string): DiffFile[] {
    const files: DiffFile[] = [];

    for (const line of diff.split('\n')) {
        const header = fileHeader.exec(line);

        if (header) {
            files.push({ path: header[1], diff: '' });
        } else {
            if (files.length === 0) {
                files.push({ path: null, diff: '' });
            }

            files[files.length - 1].diff += `${line}\n`;
        }
    }

    return files;
}

const extensions: Record<string, string> = {
    rs: 'rust',
    toml: 'toml',
    lock: 'toml',
    json: 'json',
    yml: 'yaml',
    yaml: 'yaml',
    md: 'markdown',
    css: 'css',
    ts: 'typescript',
    tsx: 'tsx',
    js: 'javascript',
    mjs: 'javascript',
    cjs: 'javascript',
    jsx: 'javascript',
    php: 'php',
    vue: 'vue',
    sql: 'sql',
    html: 'html',
    sh: 'shellscript',
};

const grammars: Record<string, () => Promise<unknown>> = {
    rust: () => import('shiki/langs/rust.mjs'),
    toml: () => import('shiki/langs/toml.mjs'),
    json: () => import('shiki/langs/json.mjs'),
    yaml: () => import('shiki/langs/yaml.mjs'),
    markdown: () => import('shiki/langs/markdown.mjs'),
    css: () => import('shiki/langs/css.mjs'),
    typescript: () => import('shiki/langs/typescript.mjs'),
    tsx: () => import('shiki/langs/tsx.mjs'),
    javascript: () => import('shiki/langs/javascript.mjs'),
    php: () => import('shiki/langs/php.mjs'),
    vue: () => import('shiki/langs/vue.mjs'),
    sql: () => import('shiki/langs/sql.mjs'),
    html: () => import('shiki/langs/html.mjs'),
    shellscript: () => import('shiki/langs/shellscript.mjs'),
};

/** The grammar for a file, or null when it has none and the code stays plain. */
export function languageOf(path: string): string | null {
    const name = path.slice(path.lastIndexOf('/') + 1);
    const extension = name.includes('.') ? name.slice(name.lastIndexOf('.') + 1).toLowerCase() : '';

    return extensions[extension] ?? null;
}

let highlighter: Promise<HighlighterCore> | null = null;

/** One highlighter for the whole page, built on first use; grammars load one at a time as files need them. */
function getHighlighter(): Promise<HighlighterCore> {
    highlighter ??= (async () => {
        const [{ createHighlighterCore }, { createJavaScriptRegexEngine }] = await Promise.all([
            import('shiki/core'),
            import('shiki/engine/javascript'),
        ]);

        return createHighlighterCore({
            themes: [
                import('shiki/themes/github-light-high-contrast.mjs'),
                import('shiki/themes/github-dark-high-contrast.mjs'),
            ],
            langs: [],
            engine: createJavaScriptRegexEngine(),
        });
    })();

    return highlighter;
}

/**
 * Adds syntax tokens to the diff's lines. Each hunk is read as two pieces of code, the old one (context and removed
 * lines) and the new one (context and added lines), so a string or comment spanning lines still highlights.
 */
export async function highlight(hunks: DiffHunk[], language: string | null): Promise<DiffHunk[]> {
    const load = language ? grammars[language] : undefined;

    if (!language || !load) {
        return hunks;
    }

    const shiki = await getHighlighter();

    if (!shiki.getLoadedLanguages().includes(language)) {
        await shiki.loadLanguage(load() as Promise<never>);
    }

    const options = {
        lang: language,
        themes: { light: 'github-light-high-contrast', dark: 'github-dark-high-contrast' },
        defaultColor: false,
        // A minified line has tens of thousands of tokens, too many to draw, and nobody reads it: it stays plain...
        tokenizeMaxLineLength: 2000,
    } as const;

    return hunks.map((hunk) => {
        const oldSide = hunk.lines.filter((line) => line.kind === 'context' || line.kind === 'removed');
        const newSide = hunk.lines.filter((line) => line.kind === 'context' || line.kind === 'added');

        const oldTokens = shiki.codeToTokens(oldSide.map((line) => line.text).join('\n'), options).tokens;
        const newTokens = shiki.codeToTokens(newSide.map((line) => line.text).join('\n'), options).tokens;

        const tokensFor = new Map<(typeof hunk.lines)[number], Token[]>();

        for (const [side, tokens] of [
            [oldSide, oldTokens],
            [newSide, newTokens],
        ] as const) {
            side.forEach((line, index) => {
                if (line.kind !== 'context' || side === newSide) {
                    tokensFor.set(
                        line,
                        (tokens[index] ?? []).map((token) => ({
                            content: token.content,
                            style: token.htmlStyle as Record<string, string> | undefined,
                        })),
                    );
                }
            });
        }

        return { ...hunk, lines: hunk.lines.map((line) => ({ ...line, tokens: tokensFor.get(line) })) };
    });
}
