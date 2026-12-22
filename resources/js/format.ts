const dateTime = new Intl.DateTimeFormat('pt-BR', { dateStyle: 'medium', timeStyle: 'short' });

/** A timestamp from the server, such as `2026-12-18T14:05:00Z`, in the reviewer's local time. */
export function formatDateTime(timestamp: string): string {
    return dateTime.format(new Date(timestamp));
}

/** A length of time as people say it: "45 min", "1 h", "1 h 20 min". */
export function formatMinutes(minutes: number): string {
    const hours = Math.floor(minutes / 60);
    const rest = minutes % 60;

    if (hours === 0) {
        return `${rest} min`;
    }

    return rest === 0 ? `${hours} h` : `${hours} h ${rest} min`;
}
