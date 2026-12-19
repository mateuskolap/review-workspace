/** Joins the class names that apply, skipping the conditions that came out false. */
export function cx(...classes: (string | false | null | undefined)[]): string {
    return classes.filter(Boolean).join(' ');
}
