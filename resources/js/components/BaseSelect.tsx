import {
    Combobox,
    ComboboxContent,
    ComboboxEmpty,
    ComboboxInput,
    ComboboxItem,
    ComboboxItemIndicator,
    ComboboxList,
    ComboboxTrigger,
    ComboboxValue,
} from '@ui-sdk/react/combobox';
import {
    Select,
    SelectContent,
    SelectItem,
    SelectItemIndicator,
    SelectList,
    SelectTrigger,
    SelectValue,
} from '@ui-sdk/react/select';
import { Check, ChevronDown, Search } from 'lucide-react';
import { type CSSProperties, type ReactNode, type Ref, useState } from 'react';

import { cx } from '@/classes';
import { GlassPopupAnchor, GlassPopupSurface, useGlassPopup } from '@/components/liquid-glass';
import { search } from '@/search';

interface Props {
    options: string[];
    value: string;
    onChange: (value: string) => void;
    placeholder: string;
    /** Submits the value with a form post under this name. */
    name?: string;
    disabled?: boolean;
    /** Shows a search field over the options. Leave it out for a short list, where it only gets in the way. */
    searchable?: boolean;
    searchPlaceholder?: string;
    renderOption?: (option: string) => ReactNode;
    id?: string;
    'aria-describedby'?: string;
    'aria-invalid'?: boolean;
    className?: string;
    ref?: Ref<HTMLButtonElement>;
}

const triggerClass =
    'flex h-12 w-full cursor-pointer items-center justify-between gap-3 rounded-full border border-black/10 bg-white/60 pr-4 pl-5 text-left text-fg outline-none select-none focus-visible:ring-2 focus-visible:ring-accent focus-visible:ring-offset-2 focus-visible:ring-offset-canvas disabled:cursor-not-allowed disabled:opacity-50 aria-invalid:border-danger dark:border-white/15 dark:bg-white/10';

const itemClass =
    'relative flex min-h-10 cursor-pointer items-center gap-2 rounded-2xl px-3.5 py-1 outline-none select-none data-[highlighted]:bg-black/8 dark:data-[highlighted]:bg-white/12';

/**
 * Picks one option from a list that may be long, such as a repository's branches: the list swells out of the button
 * as one body of Liquid Glass (the kit's GlassPopup, as on GlassSelect), with a search field on top that ranks by
 * prefix, then substring, then letters in order. UI SDK's Combobox owns the keyboard, focus and ARIA. A short list
 * leaves the search out with `searchable={false}`, on UI SDK's Select, with the same button and list.
 */
export default function BaseSelect({
    options,
    value,
    onChange,
    placeholder,
    name,
    disabled = false,
    searchable = true,
    searchPlaceholder = 'Buscar…',
    renderOption = (option) => option,
    className,
    ref,
    ...attributes
}: Props) {
    const popup = useGlassPopup({ matchWidth: true });
    const [query, setQuery] = useState('');
    const [button, setButton] = useState<HTMLButtonElement | null>(null);

    const results = search(options, query, (option) => option);

    if (!searchable) {
        return (
            <Select
                value={value === '' ? null : value}
                onValueChange={(next: unknown) => typeof next === 'string' && onChange(next)}
                disabled={disabled}
                name={name}
            >
                <SelectTrigger {...attributes} ref={ref} data-glass-host="" className={cx(triggerClass, className)}>
                    <GlassPopupAnchor popup={popup} />
                    <SelectValue>
                        {(state: { label: string }) =>
                            state.label ? (
                                <span className="truncate">{state.label}</span>
                            ) : (
                                <span className="truncate font-sans text-base text-fg-subtle">{placeholder}</span>
                            )
                        }
                    </SelectValue>
                    <ChevronDown className="shrink-0 opacity-60" aria-hidden="true" />
                </SelectTrigger>

                <SelectContent
                    data-glass-popup=""
                    data-glass-skip=""
                    sideOffset={12}
                    className="rounded-3xl p-1.5 text-fg outline-none"
                >
                    <GlassPopupSurface popup={popup} />
                    <SelectList className="max-h-72 overflow-y-auto rounded-[18px] outline-none">
                        {options.map((option, index) => (
                            <SelectItem
                                key={option}
                                value={option}
                                label={option}
                                style={{ '--glass-i': index } as CSSProperties}
                                className={itemClass}
                            >
                                <span className="min-w-0 flex-1 truncate">{renderOption(option)}</span>
                                <SelectItemIndicator>
                                    <Check className="shrink-0 text-accent" aria-hidden="true" />
                                </SelectItemIndicator>
                            </SelectItem>
                        ))}
                    </SelectList>
                </SelectContent>
            </Select>
        );
    }

    return (
        <Combobox
            value={value === '' ? null : value}
            onValueChange={(next: unknown) => typeof next === 'string' && onChange(next)}
            query={query}
            onQueryChange={setQuery}
            filter={false}
            autoHighlight="always"
            onOpenChange={(open) => open && setQuery('')}
            onOpenChangeComplete={(open) => !open && button?.focus()}
            disabled={disabled}
            name={name}
        >
            <ComboboxTrigger
                {...attributes}
                ref={(element: HTMLButtonElement | null) => {
                    setButton(element);

                    if (typeof ref === 'function') {
                        ref(element);
                    } else if (ref) {
                        ref.current = element;
                    }
                }}
                data-glass-host=""
                className={cx(triggerClass, className)}
            >
                <GlassPopupAnchor popup={popup} />
                <ComboboxValue>
                    {(state: { label: string }) =>
                        state.label ? (
                            <span className="truncate">{state.label}</span>
                        ) : (
                            <span className="truncate font-sans text-base text-fg-subtle">{placeholder}</span>
                        )
                    }
                </ComboboxValue>
                <ChevronDown className="shrink-0 opacity-60" aria-hidden="true" />
            </ComboboxTrigger>

            <ComboboxContent
                anchor={button}
                data-glass-popup=""
                data-glass-skip=""
                sideOffset={12}
                className="rounded-3xl p-1.5 text-fg outline-none"
            >
                <GlassPopupSurface popup={popup} />
                <div className="flex items-center gap-2 px-3.5">
                    <Search className="shrink-0 text-fg-subtle" aria-hidden="true" />
                    <ComboboxInput
                        // oxlint-disable-next-line jsx-a11y/no-autofocus -- the list opens to be searched
                        autoFocus
                        aria-label={searchPlaceholder}
                        placeholder={searchPlaceholder}
                        autoComplete="off"
                        spellCheck="false"
                        className="h-10 min-w-0 flex-1 bg-transparent font-sans text-base text-fg outline-none placeholder:text-fg-subtle"
                    />
                </div>
                <ComboboxEmpty className="px-3.5 py-6 text-center text-sm text-fg-muted">
                    Nenhum resultado
                </ComboboxEmpty>
                <ComboboxList className="max-h-72 overflow-y-auto rounded-[18px] outline-none">
                    {results.map((option, index) => (
                        <ComboboxItem
                            key={option}
                            value={option}
                            label={option}
                            style={{ '--glass-i': index } as CSSProperties}
                            className={itemClass}
                        >
                            <span className="min-w-0 flex-1 truncate">{renderOption(option)}</span>
                            <ComboboxItemIndicator>
                                <Check className="shrink-0 text-accent" aria-hidden="true" />
                            </ComboboxItemIndicator>
                        </ComboboxItem>
                    ))}
                </ComboboxList>
            </ComboboxContent>
        </Combobox>
    );
}
