const dateTime = new Intl.DateTimeFormat('pt-BR', { dateStyle: 'medium', timeStyle: 'short' });

/** A timestamp from the server, such as `2026-12-18T14:05:00Z`, in the reviewer's local time. */
export function formatDateTime(timestamp: string): string {
    return dateTime.format(new Date(timestamp));
}
