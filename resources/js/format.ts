const dateTime = new Intl.DateTimeFormat('pt-BR', { dateStyle: 'medium', timeStyle: 'short' });

/** A timestamp from the server, such as `2026-12-18T14:05:00Z`, in the reviewer's local time. */
export function formatDateTime(timestamp: string): string {
    return dateTime.format(new Date(timestamp));
}

const relative = new Intl.RelativeTimeFormat('pt-BR', { numeric: 'auto' });

const units: [Intl.RelativeTimeFormatUnit, number][] = [
    ['year', 365 * 24 * 60 * 60],
    ['month', 30 * 24 * 60 * 60],
    ['day', 24 * 60 * 60],
    ['hour', 60 * 60],
    ['minute', 60],
];

/** How long ago a timestamp from the server was: "agora", "há 5 minutos", "ontem". */
export function formatElapsed(timestamp: string): string {
    const seconds = Math.max(0, (Date.now() - new Date(timestamp).getTime()) / 1000);
    const [unit, length] = units.find(([, length]) => seconds >= length) ?? ['second', Infinity];

    return relative.format(-Math.floor(seconds / length) || 0, unit);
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
