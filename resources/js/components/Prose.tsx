/** The AI's plain text, with the names of code it wraps in backticks set as code. */
export default function Prose({ text }: { text: string }) {
    return (
        <p className="break-words whitespace-pre-wrap text-fg">
            {text.split('`').map((part, index) =>
                index % 2 === 1 ? (
                    <code key={index} className="rounded-md bg-fill-strong px-1 py-px font-mono text-code">
                        {part}
                    </code>
                ) : (
                    part
                ),
            )}
        </p>
    );
}
