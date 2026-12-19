import { Check, ChevronDown, Search } from 'lucide-react';
import {
    type ButtonHTMLAttributes,
    type FocusEvent,
    type KeyboardEvent,
    type ReactNode,
    type Ref,
    useEffect,
    useId,
    useRef,
    useState,
} from 'react';

import { cx } from '@/classes';
import { search } from '@/search';

interface Props extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'value' | 'onChange'> {
    options: string[];
    value: string;
    onChange: (value: string) => void;
    placeholder: string;
    /** Submits the value with a native form post, through a hidden input. */
    name?: string;
    disabled?: boolean;
    searchPlaceholder?: string;
    renderOption?: (option: string) => ReactNode;
    ref?: Ref<HTMLButtonElement>;
}

export default function BaseSelect({
    options,
    value,
    onChange,
    placeholder,
    name,
    disabled = false,
    searchPlaceholder = 'Buscar…',
    renderOption = (option) => option,
    ref,
    className,
    ...attributes
}: Props) {
    const [open, setOpen] = useState(false);
    const [query, setQuery] = useState('');
    const [activeIndex, setActiveIndex] = useState(0);
    const trigger = useRef<HTMLButtonElement | null>(null);
    const list = useRef<HTMLUListElement>(null);
    const listId = useId();

    const results = search(options, query, (option) => option);
    const optionId = (index: number) => `${listId}-${index}`;

    useEffect(() => {
        list.current?.querySelector(`#${CSS.escape(optionId(activeIndex))}`)?.scrollIntoView({ block: 'nearest' });
    });

    function show(initialQuery = ''): void {
        if (disabled) {
            return;
        }

        setQuery(initialQuery);
        setActiveIndex(Math.max(search(options, initialQuery, (option) => option).indexOf(value), 0));
        setOpen(true);
    }

    function close(returnFocus = false): void {
        setOpen(false);

        if (returnFocus) {
            trigger.current?.focus();
        }
    }

    function choose(option: string | undefined): void {
        if (option !== undefined) {
            onChange(option);
        }

        close(true);
    }

    function move(step: number): void {
        const count = results.length;

        if (count > 0) {
            setActiveIndex((activeIndex + step + count) % count);
        }
    }

    function onTriggerKeyDown(event: KeyboardEvent<HTMLButtonElement>): void {
        if (['Enter', ' ', 'ArrowDown', 'ArrowUp'].includes(event.key)) {
            show();
        } else if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
            show(event.key);
        } else {
            return;
        }

        event.preventDefault();
    }

    function onSearchKeyDown(event: KeyboardEvent<HTMLInputElement>): void {
        if (event.key === 'ArrowDown') {
            move(1);
        } else if (event.key === 'ArrowUp') {
            move(-1);
        } else if (event.key === 'Enter') {
            choose(results[activeIndex]);
        } else if (event.key === 'Escape') {
            // Stops a surrounding dialog from closing along with the list.
            event.stopPropagation();
            close(true);
        } else {
            return;
        }

        event.preventDefault();
    }

    /** Closes when focus leaves the open list, whether by Tab, Shift+Tab or a click outside. */
    function onBlur(event: FocusEvent<HTMLDivElement>): void {
        // The search field takes focus before the list's ref is set, so ask the wrapper, which holds both...
        if (open && !event.currentTarget.contains(event.relatedTarget as Node | null)) {
            close();
        }
    }

    return (
        <div className="relative" onBlur={onBlur}>
            <button
                {...attributes}
                ref={(element) => {
                    trigger.current = element;

                    if (typeof ref === 'function') {
                        ref(element);
                    } else if (ref) {
                        ref.current = element;
                    }
                }}
                type="button"
                role="combobox"
                aria-haspopup="listbox"
                aria-expanded={open}
                aria-controls={open ? listId : undefined}
                disabled={disabled}
                className={cx(
                    'flex h-9 w-full items-center rounded-md border border-border-strong bg-canvas pr-9 pl-3 text-left text-fg transition-colors duration-150 hover:border-fg-subtle aria-invalid:border-danger disabled:opacity-60 disabled:hover:border-border-strong',
                    className,
                )}
                onMouseDown={(event) => open && event.preventDefault()}
                onClick={() => (open ? close(true) : show())}
                onKeyDown={onTriggerKeyDown}
            >
                {value !== '' ? (
                    <span className="truncate">{value}</span>
                ) : (
                    <span className="truncate font-sans text-base text-fg-subtle">{placeholder}</span>
                )}
            </button>
            <ChevronDown
                className={cx(
                    'pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 text-fg-subtle transition-transform duration-150',
                    open && 'rotate-180',
                )}
                aria-hidden="true"
            />
            {name && <input type="hidden" name={name} value={value} />}

            {open && (
                <div className="absolute top-full left-0 z-20 mt-1 flex w-full origin-top animate-dialog-in flex-col overflow-hidden rounded-lg border border-border bg-raised shadow-lg shadow-black/10">
                    <div className="flex items-center gap-2 border-b border-border px-3">
                        <Search className="shrink-0 text-fg-subtle" aria-hidden="true" />
                        <input
                            // oxlint-disable-next-line jsx-a11y/no-autofocus -- the list opens to be searched
                            autoFocus
                            value={query}
                            onChange={(event) => {
                                setQuery(event.target.value);
                                setActiveIndex(0);
                            }}
                            type="text"
                            role="combobox"
                            aria-autocomplete="list"
                            aria-expanded="true"
                            aria-label={searchPlaceholder}
                            aria-controls={listId}
                            aria-activedescendant={results.length ? optionId(activeIndex) : undefined}
                            placeholder={searchPlaceholder}
                            autoComplete="off"
                            spellCheck="false"
                            className="h-9 min-w-0 flex-1 bg-transparent text-fg outline-none placeholder:text-fg-subtle"
                            onKeyDown={onSearchKeyDown}
                        />
                    </div>

                    {/* mousedown would move focus off the search field and close the list before the click lands. */}
                    <ul
                        hidden={!results.length}
                        id={listId}
                        ref={list}
                        role="listbox"
                        tabIndex={-1}
                        className="flex max-h-60 flex-col gap-0.5 overflow-y-auto p-1"
                        onMouseDown={(event) => event.preventDefault()}
                    >
                        {results.map((option, index) => (
                            <li
                                id={optionId(index)}
                                key={option}
                                role="option"
                                aria-selected={option === value}
                                className={cx(
                                    'flex min-h-8 cursor-pointer items-center gap-2 rounded-md px-2 py-1 transition-colors duration-100',
                                    index === activeIndex ? 'bg-selected text-fg' : 'text-fg-muted',
                                )}
                                onMouseMove={() => setActiveIndex(index)}
                                onClick={() => choose(option)}
                            >
                                <span className="min-w-0 flex-1 truncate">{renderOption(option)}</span>
                                {option === value && <Check className="shrink-0 text-accent" aria-hidden="true" />}
                            </li>
                        ))}
                    </ul>
                    {!results.length && (
                        <p
                            className="px-3 py-6 text-center text-sm text-fg-muted"
                            onMouseDown={(event) => event.preventDefault()}
                        >
                            Nenhum resultado
                        </p>
                    )}
                </div>
            )}
        </div>
    );
}
