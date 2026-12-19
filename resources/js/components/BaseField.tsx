import { type ReactNode, useId } from 'react';

export interface FieldControl {
    id: string;
    'aria-describedby': string | undefined;
    'aria-invalid': boolean;
}

interface Props {
    label: string;
    hint?: string;
    error?: string;
    /** Renders the control, wired to the label and to the hint or error below it. */
    children: (control: FieldControl) => ReactNode;
}

export default function BaseField({ label, hint, error, children }: Props) {
    const id = useId();
    const messageId = `${id}-message`;
    const message = error ?? hint;

    return (
        <div className="flex flex-col gap-1.5">
            <label htmlFor={id} className="text-sm font-medium text-fg">
                {label}
            </label>
            {children({ id, 'aria-describedby': message ? messageId : undefined, 'aria-invalid': Boolean(error) })}
            {message && (
                <p id={messageId} className={error ? 'text-sm text-danger' : 'text-sm text-fg-subtle'}>
                    {message}
                </p>
            )}
        </div>
    );
}
