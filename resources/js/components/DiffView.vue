<script setup lang="ts">
import { ref, watch } from 'vue';

import { type DiffHunk, type DiffLine, highlight, languageOf, parseDiff } from '@/highlight';

const props = defineProps<{
    diff: string;
    filePath: string;
    /** The language the analysis read the file as; without it the file extension decides. */
    language: string | null;
}>();

const hunks = ref<DiffHunk[]>([]);
let latest = 0;

const rows: Record<DiffLine['kind'], string> = {
    context: '',
    added: 'bg-success/10',
    removed: 'bg-danger/10',
    note: 'text-fg-muted italic',
};

const signs: Record<DiffLine['kind'], string> = { context: ' ', added: '+', removed: '−', note: '' };

// The plain text shows at once; the highlighted tokens replace it as soon as the grammar is ready...
watch(
    () => [props.diff, props.filePath, props.language] as const,
    async ([diff, filePath, language]) => {
        const run = ++latest;
        const plain = parseDiff(diff);
        hunks.value = plain;

        try {
            const highlighted = await highlight(plain, language ?? languageOf(filePath));

            if (run === latest) {
                hunks.value = highlighted;
            }
        } catch {
            // A grammar that fails to load only costs the colors; the diff stays readable...
        }
    },
    { immediate: true },
);
</script>

<template>
    <div class="overflow-x-auto rounded-xl border border-border bg-raised font-mono text-code">
        <div class="min-w-max py-2">
            <template v-for="(hunk, hunkIndex) in hunks" :key="hunkIndex">
                <div
                    v-if="hunk.header"
                    class="mt-2 border-y border-border bg-surface px-4 py-1 text-fg-muted first:mt-0 first:border-t-0"
                >
                    {{ hunk.header }}
                </div>
                <div v-for="(line, lineIndex) in hunk.lines" :key="lineIndex" class="flex" :class="rows[line.kind]">
                    <span class="w-12 shrink-0 pr-2 text-right text-fg-subtle select-none tabular-nums">
                        {{ line.oldNumber }}
                    </span>
                    <span class="w-12 shrink-0 pr-2 text-right text-fg-subtle select-none tabular-nums">
                        {{ line.newNumber }}
                    </span>
                    <span
                        class="w-6 shrink-0 text-center select-none"
                        :class="line.kind === 'added' ? 'text-success' : 'text-danger'"
                        aria-hidden="true"
                    >
                        {{ signs[line.kind] }}
                    </span>
                    <span class="sr-only">
                        {{ line.kind === 'added' ? 'Adicionada:' : line.kind === 'removed' ? 'Removida:' : '' }}
                    </span>
                    <code class="pr-4 whitespace-pre">
                        <template v-if="line.tokens">
                            <span
                                v-for="(token, tokenIndex) in line.tokens"
                                :key="tokenIndex"
                                class="token"
                                :style="token.style"
                                >{{ token.content }}</span
                            >
                        </template>
                        <template v-else>{{ line.text }}</template>
                    </code>
                </div>
            </template>
        </div>
    </div>
</template>
