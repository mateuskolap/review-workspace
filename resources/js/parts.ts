import { isCollapsed } from '@/steps';
import type { RoundPart, Step } from '@/types/models';

/** What a list of the script draws: its steps, and the heading of each part before the steps of the part. */
export type ScriptRow = { key: number; step: Step; index: number } | { key: number; part: RoundPart; steps: Step[] };

/** The rows of a script. The key of a step is its id, and the one of a part is negative, so they never meet. */
export function scriptRows(steps: Step[], parts: RoundPart[]): ScriptRow[] {
    const rows: ScriptRow[] = [];
    let partId: number | null = null;

    steps.forEach((step, index) => {
        const part = step.part_id === partId ? undefined : parts.find((candidate) => candidate.id === step.part_id);

        if (part) {
            rows.push({ key: -part.id, part, steps: steps.filter((candidate) => candidate.part_id === part.id) });
        }

        partId = step.part_id;
        rows.push({ key: step.id, step, index });
    });

    return rows;
}

/** How long the steps should take to review, or null when none of them has an estimate or takes any time. */
export function minutesOf(steps: Step[]): number | null {
    const seconds = steps.reduce((sum, step) => sum + (step.estimated_seconds ?? 0), 0);

    return seconds > 0 ? Math.ceil(seconds / 60) : null;
}

/**
 * What a part without a title is known by: the files with most of its steps, "src/cart.rs, src/money.rs e mais 3 arquivos". Each keeps
 * its folder, as many share a name such as `mod.rs` or `index.ts`.
 */
export function filesOf(steps: Step[]): string {
    const counts = new Map<string, number>();

    for (const step of steps) {
        counts.set(step.file_path, (counts.get(step.file_path) ?? 0) + (isCollapsed(step) ? 0 : 1));
    }

    const names = [...counts]
        .sort(([, one], [, other]) => other - one)
        .map(([path]) => path.split('/').slice(-2).join('/'));
    const others = names.length - 2;

    if (others <= 0) {
        return names.join(' e ');
    }

    return `${names.slice(0, 2).join(', ')} e mais ${others === 1 ? '1 arquivo' : `${others} arquivos`}`;
}
