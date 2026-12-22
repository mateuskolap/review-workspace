import ReactMarkdown, { type Components } from 'react-markdown';
import remarkGfm from 'remark-gfm';

// Headings are set like strong paragraphs: in a narrow column, a scale of titles only gets in the way...
const heading: Components['h1'] = ({ children }) => <p className="font-semibold text-fg">{children}</p>;

const components: Components = {
    h1: heading,
    h2: heading,
    h3: heading,
    h4: heading,
    h5: heading,
    h6: heading,
    p: ({ children }) => <p className="break-words">{children}</p>,
    ul: ({ children }) => <ul className="flex list-disc flex-col gap-1.5 pl-5 marker:text-fg-subtle">{children}</ul>,
    ol: ({ children, start }) => (
        <ol start={start} className="flex list-decimal flex-col gap-1.5 pl-5 marker:text-fg-subtle">
            {children}
        </ol>
    ),
    a: ({ children, href }) => (
        <a href={href} target="_blank" rel="noreferrer" className="break-all text-accent hover:underline">
            {children}
        </a>
    ),
    code: ({ children }) => (
        <code className="rounded-md bg-fill-strong px-1 py-px font-mono text-code break-words">{children}</code>
    ),
    pre: ({ children }) => (
        <pre className="overflow-x-auto rounded-card bg-fill px-4 py-3 [&_code]:bg-transparent [&_code]:p-0 [&_code]:break-normal">
            {children}
        </pre>
    ),
    table: ({ children }) => (
        <div className="overflow-x-auto rounded-card bg-fill">
            <table className="w-full text-left">{children}</table>
        </div>
    ),
    th: ({ children }) => <th className="px-4 py-2 font-semibold">{children}</th>,
    td: ({ children }) => <td className="border-t border-separator px-4 py-2 align-top">{children}</td>,
    blockquote: ({ children }) => (
        <blockquote className="flex flex-col gap-3 border-l-2 border-border-strong pl-3 text-fg-muted">
            {children}
        </blockquote>
    ),
};

/** Text in Markdown, from the AI or from the reviewed repository. HTML in it stays text, and images are left out, as they would load from outside. */
export default function Markdown({ text }: { text: string }) {
    return (
        <div className="flex min-w-0 flex-col gap-3 text-fg">
            <ReactMarkdown remarkPlugins={[remarkGfm]} components={components} disallowedElements={['img']}>
                {text}
            </ReactMarkdown>
        </div>
    );
}
