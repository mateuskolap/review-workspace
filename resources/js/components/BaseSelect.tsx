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
import { type ReactNode, type Ref, useState } from 'react';

import { cx } from '@/classes';
import { GlassLayer } from '@/components/liquid-glass/glass-layer';
import Spinner from '@/components/Spinner';
import { controlGlass } from '@/glass';
import { search } from '@/search';

interface Props {
    options: string[];
    value: string;
    onChange: (value: string) => void;
    placeholder: string;
    /** Submits the value with a form post under this name. */
    name?: string;
    disabled?: boolean;
    /** Its options are still on their way, which the placeholder says; nothing to pick until then. */
    loading?: boolean;
    /** Shows a search field over the options. Leave it out for a short list, where it only gets in the way. */
    searchable?: boolean;
    searchPlaceholder?: string;
    renderOption?: (option: string) => ReactNode;
    id?: string;
    /** Names the control when no label on the page does. */
    'aria-label'?: string;
    'aria-describedby'?: string;
    'aria-invalid'?: boolean;
    className?: string;
    ref?: Ref<HTMLButtonElement>;
}

const triggerClass =
    'control flex h-10 w-full cursor-pointer items-center justify-between gap-3 rounded-full px-4 text-left text-fg select-none disabled:cursor-not-allowed disabled:not-aria-busy:opacity-50 aria-invalid:border-danger';

const contentClass = 'menu-surface w-(--anchor-width)';

/**
 * Picks one option from a list that may be long, such as a repository's branches: a button like the
 * others, and a list on the surface every menu shares, with a search field on top that ranks by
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
    loading = false,
    searchable = true,
    searchPlaceholder = 'Buscar…',
    renderOption = (option) => option,
    className,
    ref,
    ...attributes
}: Props) {
    const [query, setQuery] = useState('');
    const [button, setButton] = useState<HTMLButtonElement | null>(null);

    const indicator = loading ? (
        <Spinner className="text-accent" />
    ) : (
        <ChevronDown className="shrink-0 text-fg-subtle" aria-hidden="true" />
    );
    const results = search(options, query, (option) => option);

    if (!searchable) {
        return (
            <Select
                value={value === '' ? null : value}
                onValueChange={(next: unknown) => typeof next === 'string' && onChange(next)}
                disabled={disabled || loading}
                name={name}
            >
                <SelectTrigger
                    {...attributes}
                    aria-busy={loading || undefined}
                    ref={ref}
                    data-glass-host=""
                    className={cx(triggerClass, className)}
                >
                    <GlassLayer material="tinted" optics={controlGlass} />
                    <SelectValue>
                        {(state: { label: string }) =>
                            state.label ? (
                                <span className="truncate">{state.label}</span>
                            ) : (
                                <span
                                    className={cx('truncate font-sans text-base text-fg-subtle', loading && 'shimmer')}
                                >
                                    {placeholder}
                                </span>
                            )
                        }
                    </SelectValue>
                    {indicator}
                </SelectTrigger>

                <SelectContent sideOffset={8} className={contentClass}>
                    <SelectList className="max-h-72 overflow-y-auto rounded-row outline-none">
                        {options.map((option) => (
                            <SelectItem key={option} value={option} label={option} className="menu-item">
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
            disabled={disabled || loading}
            name={name}
        >
            <ComboboxTrigger
                {...attributes}
                aria-busy={loading || undefined}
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
                <GlassLayer material="tinted" optics={controlGlass} />
                <ComboboxValue>
                    {(state: { label: string }) =>
                        state.label ? (
                            <span className="truncate">{state.label}</span>
                        ) : (
                            <span className={cx('truncate font-sans text-base text-fg-subtle', loading && 'shimmer')}>
                                {placeholder}
                            </span>
                        )
                    }
                </ComboboxValue>
                {indicator}
            </ComboboxTrigger>

            <ComboboxContent anchor={button} sideOffset={8} className={contentClass}>
                <div className="flex items-center gap-2 px-3">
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
                {/* Always there, for screen readers to hear it change, so it takes room only once it has something to say. */}
                <ComboboxEmpty className="text-center text-sm text-fg-muted not-empty:px-3 not-empty:py-6">
                    Nenhum resultado
                </ComboboxEmpty>
                <ComboboxList className="max-h-72 overflow-y-auto rounded-row outline-none">
                    {results.map((option) => (
                        <ComboboxItem key={option} value={option} label={option} className="menu-item">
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
