/**
 * Filters items by a typed query, ignoring case and accents. Ranks prefix matches first,
 * then substrings, then letters in order ("rvs" finds "Revisões"). An empty query keeps every item in order.
 */
export function search<T>(items: readonly T[], query: string, label: (item: T) => string): T[] {
    const needle = normalize(query.trim());

    if (!needle) {
        return [...items];
    }

    return items
        .map((item) => ({ item, score: score(normalize(label(item)), needle) }))
        .filter((result) => result.score > 0)
        .sort((a, b) => b.score - a.score)
        .map((result) => result.item);
}

function score(label: string, needle: string): number {
    if (label.startsWith(needle)) {
        return 3;
    }

    if (label.includes(needle)) {
        return 2;
    }

    let matched = 0;

    for (const character of label) {
        if (character === needle[matched]) {
            matched++;
        }
    }

    return matched === needle.length ? 1 : 0;
}

function normalize(text: string): string {
    return text
        .normalize('NFD')
        .replace(/\p{Diacritic}/gu, '')
        .toLowerCase();
}
