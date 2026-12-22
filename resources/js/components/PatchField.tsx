import { FileDiff, FolderOpen, X } from 'lucide-react';
import { type DragEvent, useRef, useState } from 'react';

import { cx } from '@/classes';
import BaseButton from '@/components/BaseButton';
import BaseField from '@/components/BaseField';
import BaseTextarea from '@/components/BaseTextarea';
import Spinner from '@/components/Spinner';

/** A `.patch` as it goes to the server, and the file it came from, unless it was pasted. */
export interface PatchText {
    text: string;
    fileName: string | null;
}

export const noPatch: PatchText = { text: '', fileName: null };

/** The server takes requests of twice this, as sending the text escapes part of it. */
const largestPatch = 10 * 1024 * 1024;
const tooLarge = 'O patch pode ter no máximo 10 MB.';

interface Props {
    label: string;
    hint: string;
    error?: string;
    value: PatchText;
    onChange: (value: PatchText) => void;
    /** What is known of the patch once it is read, such as how many files it changes. */
    summary?: string;
    isReading?: boolean;
}

/** Takes a patch from a file, picked or dropped, or pasted as text. */
export default function PatchField({ label, hint, error, value, onChange, summary, isReading = false }: Props) {
    const picker = useRef<HTMLInputElement>(null);
    const [isOver, setOver] = useState(false);
    const [refusal, setRefusal] = useState<string | undefined>();

    async function take(file: File | undefined): Promise<void> {
        if (!file) {
            return;
        }

        if (file.size > largestPatch) {
            setRefusal(tooLarge);

            return;
        }

        const text = await file.text().catch(() => null);

        setRefusal(text === null ? 'Não foi possível ler o arquivo.' : undefined);

        if (text !== null) {
            onChange({ text, fileName: file.name });
        }
    }

    function write(text: string): void {
        const isTooLarge = new Blob([text]).size > largestPatch;
        setRefusal(isTooLarge ? tooLarge : undefined);

        if (!isTooLarge) {
            onChange({ text, fileName: null });
        }
    }

    function drop(event: DragEvent): void {
        event.preventDefault();
        setOver(false);
        void take(event.dataTransfer.files[0]);
    }

    return (
        <BaseField label={label} hint={summary ?? hint} error={refusal ?? error}>
            {(control) => (
                <div
                    className={cx('flex flex-col gap-3 rounded-card', isOver && 'outline-2 outline-accent')}
                    onDragOver={(event) => {
                        event.preventDefault();
                        setOver(true);
                    }}
                    onDragLeave={() => setOver(false)}
                    onDrop={drop}
                >
                    {value.fileName !== null ? (
                        <div className="flex items-center gap-3 rounded-card bg-fill px-4 py-2.5">
                            {isReading ? (
                                <Spinner />
                            ) : (
                                <FileDiff className="shrink-0 text-fg-subtle" aria-hidden="true" />
                            )}
                            <span className="min-w-0 flex-1 truncate font-mono text-code text-fg">
                                {value.fileName}
                            </span>
                            <BaseButton
                                {...control}
                                variant="ghost"
                                size="sm"
                                icon={<X />}
                                aria-label={`Tirar o arquivo ${value.fileName}`}
                                title="Tirar o arquivo"
                                onClick={() => {
                                    setRefusal(undefined);
                                    onChange(noPatch);
                                }}
                            />
                        </div>
                    ) : (
                        <>
                            <BaseTextarea
                                {...control}
                                value={value.text}
                                onChange={write}
                                rows={3}
                                spellCheck={false}
                                placeholder="Cole aqui o texto do patch, ou solte o arquivo"
                                className="font-mono text-code"
                            />
                            <BaseButton
                                size="sm"
                                className="self-start"
                                icon={<FolderOpen />}
                                onClick={() => picker.current?.click()}
                            >
                                Escolher arquivo
                            </BaseButton>
                        </>
                    )}
                    <input
                        ref={picker}
                        type="file"
                        accept=".patch,.diff,.txt,text/x-patch,text/x-diff,text/plain"
                        className="hidden"
                        aria-label="Arquivo do patch"
                        onChange={(event) => {
                            void take(event.target.files?.[0]);
                            // The same file may be picked again after it is made again...
                            event.target.value = '';
                        }}
                    />
                </div>
            )}
        </BaseField>
    );
}
