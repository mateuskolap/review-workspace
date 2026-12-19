<script setup lang="ts">
import { Head, Link, router } from '@inertiajs/vue3';
import { ArrowLeft, ChevronDown, ChevronUp, MessageSquareText, Undo2 } from '@lucide/vue';
import { computed, nextTick, ref, watch } from 'vue';

import BaseButton from '@/components/BaseButton.vue';
import BaseField from '@/components/BaseField.vue';
import BaseTextarea from '@/components/BaseTextarea.vue';
import DiffView from '@/components/DiffView.vue';
import EmptyState from '@/components/EmptyState.vue';
import KeyboardKey from '@/components/KeyboardKey.vue';
import StepList from '@/components/StepList.vue';
import { useShortcuts } from '@/composables/useShortcuts';
import { useTimeSpent } from '@/composables/useTimeSpent';
import { decisions } from '@/decisions';
import { changeTypes, kindLabel, plural } from '@/steps';
import type { ChangeRequest, Decision, Review, ReviewRound, Step } from '@/types/models';

const props = defineProps<{
    review: Review;
    round: ReviewRound;
    steps: Step[];
    step: Step;
    diff: string;
    change_request: ChangeRequest | null;
}>();

const isOpen = computed(() => props.round.status === 'in_review');
const index = computed(() => props.steps.findIndex((step) => step.id === props.step.id));
const title = computed(() => `${props.review.source.head} → ${props.review.source.base}`);
const stepUrl = (step: Step) => `/reviews/${props.review.id}/steps/${step.id}`;

const decided = computed(() => props.steps.filter((step) => step.decision !== 'pending').length);
const percent = computed(() => (props.steps.length ? Math.round((decided.value / props.steps.length) * 100) : 0));
const tally = computed(() =>
    (['approved', 'change_requested', 'doubt', 'revert_requested'] as const).map((decision) => ({
        decision,
        count: props.steps.filter((step) => step.decision === decision).length,
    })),
);

useTimeSpent(() => (isOpen.value ? `${stepUrl(props.step)}/time` : null));

// The columns scroll on their own, so each new step starts at the top of its diff and explanation...
const center = ref<HTMLElement>();
const right = ref<HTMLElement>();
const showGenerated = ref(false);

watch(
    () => props.step.id,
    () => {
        showGenerated.value = false;
        closeRequest();
        center.value?.scrollTo({ top: 0 });
        right.value?.scrollTo({ top: 0 });
    },
);

// Visits and decisions go out one at a time: a visit that starts before a decision is saved would show stale data...
let queue: Promise<void> = Promise.resolve();

function enqueue(work: () => Promise<void>): Promise<void> {
    queue = queue.then(work, work);

    return queue;
}

// Keys can come faster than the page loads, so moving by one counts from the step already asked for...
let destination: number | null = null;

function indexFrom(offset: number): number {
    return props.steps.findIndex((step) => step.id === (destination ?? props.step.id)) + offset;
}

function go(step: Step | undefined): void {
    if (!step || step.id === (destination ?? props.step.id)) {
        return;
    }

    destination = step.id;

    void enqueue(
        () =>
            new Promise((resolve) =>
                router.visit(stepUrl(step), {
                    preserveScroll: true,
                    preserveState: true,
                    onFinish: () => {
                        destination = destination === step.id ? null : destination;
                        resolve();
                    },
                }),
            ),
    );
}

const notice = ref('');
let noticeTimer: number | undefined;

function goToNextPending(): void {
    const after = props.steps.slice(index.value + 1);
    const before = props.steps.slice(0, Math.max(index.value, 0));
    const next = [...after, ...before].find((step) => step.decision === 'pending');

    if (next) {
        go(next);

        return;
    }

    notice.value = 'Não há passos pendentes.';
    window.clearTimeout(noticeTimer);
    noticeTimer = window.setTimeout(() => (notice.value = ''), 3000);
}

const saving = ref(false);
const bodyError = ref('');

function decide(decision: Decision, body?: string): Promise<boolean> {
    if (!isOpen.value) {
        return Promise.resolve(false);
    }

    return new Promise((resolve) => {
        void enqueue(
            () =>
                new Promise<void>((done) => {
                    saving.value = true;
                    router.put(
                        `${stepUrl(props.step)}/decision`,
                        { decision, body },
                        {
                            preserveScroll: true,
                            preserveState: true,
                            onSuccess: () => resolve(true),
                            onError: (errors) => {
                                bodyError.value = errors.body ?? '';
                                resolve(false);
                            },
                            onFinish: () => {
                                saving.value = false;
                                done();
                            },
                        },
                    );
                }),
        );
    });
}

/** Picking the decision that is already set takes it back. */
function toggle(decision: Decision): void {
    void decide(props.step.decision === decision ? 'pending' : decision);
}

// The text of a request is written in a panel docked under the diff, so the code stays in view while typing...
const requestKind = ref<'change' | 'revert' | null>(null);
const requestText = ref('');
const requestField = ref<InstanceType<typeof BaseTextarea>>();

async function openRequest(kind: 'change' | 'revert'): Promise<void> {
    if (!isOpen.value) {
        return;
    }

    if (requestKind.value !== kind) {
        requestText.value = props.change_request?.kind === kind ? (props.change_request.body ?? '') : '';
        bodyError.value = '';
        requestKind.value = kind;
    }

    await nextTick();
    (requestField.value?.$el as HTMLTextAreaElement | undefined)?.focus();
}

function closeRequest(): void {
    requestKind.value = null;
}

async function submitRequest(): Promise<void> {
    if (requestKind.value === 'change' && requestText.value.trim() === '') {
        bodyError.value = 'Descreva a alteração que você quer.';

        return;
    }

    const decision = requestKind.value === 'change' ? 'change_requested' : 'revert_requested';

    if (await decide(decision, requestText.value)) {
        closeRequest();
    }
}

const actions = computed(() => [
    { decision: 'approved' as const, key: 'a', label: 'Aprovar', run: () => toggle('approved') },
    { decision: 'change_requested' as const, key: 'c', label: 'Pedir alteração', run: () => openRequest('change') },
    { decision: 'doubt' as const, key: 'd', label: 'Dúvida', run: () => toggle('doubt') },
    { decision: 'revert_requested' as const, key: 'r', label: 'Pedir reversão', run: () => openRequest('revert') },
]);

useShortcuts([
    { key: 'j', description: 'Ir para o próximo passo', handler: () => go(props.steps[indexFrom(1)]) },
    { key: 'k', description: 'Voltar ao passo anterior', handler: () => go(props.steps[indexFrom(-1)]) },
    { key: 'u', description: 'Ir para o próximo passo pendente', handler: goToNextPending },
    { key: 'a', description: 'Aprovar o passo', handler: () => toggle('approved') },
    { key: 'c', description: 'Pedir uma alteração', handler: () => openRequest('change') },
    { key: 'd', description: 'Marcar dúvida ou adiar', handler: () => toggle('doubt') },
    { key: 'r', description: 'Pedir a reversão', handler: () => openRequest('revert') },
]);
</script>

<template>
    <Head :title="`${step.symbol_name ?? step.file_path} · ${title}`" />

    <!-- Positioned and clipped on purpose: the screen-reader-only texts are absolutely positioned, and without a
         positioned ancestor each one stretches the page to where it sits in its scrolling column... -->
    <div
        class="relative flex h-screen min-w-0 flex-col overflow-hidden transition-[margin] duration-200 ease-out sidebar-closed:-ml-12"
    >
        <header
            class="flex h-14 shrink-0 items-center gap-4 border-b border-border px-4 transition-[padding] duration-200 ease-out sidebar-closed:pl-16"
        >
            <Link
                :href="`/reviews/${review.id}`"
                class="flex shrink-0 items-center gap-1.5 rounded-md text-fg-muted hover:text-fg"
                title="Voltar à visão geral da revisão"
            >
                <ArrowLeft aria-hidden="true" />
                Visão geral
            </Link>
            <h1 class="min-w-0 truncate font-semibold tracking-tight text-fg" :title="title">{{ title }}</h1>
            <span class="shrink-0 text-fg-muted">Rodada {{ round.number }}</span>

            <div class="ml-auto flex shrink-0 items-center gap-3">
                <p v-if="notice" role="status" class="text-fg-muted">{{ notice }}</p>
                <div class="flex items-center gap-1">
                    <BaseButton
                        variant="ghost"
                        size="icon"
                        aria-label="Passo anterior"
                        title="Passo anterior (k)"
                        :disabled="index <= 0"
                        @click="go(steps[index - 1])"
                    >
                        <ChevronUp />
                    </BaseButton>
                    <span class="min-w-20 text-center text-fg-muted tabular-nums">
                        Passo {{ step.position }} de {{ steps.length }}
                    </span>
                    <BaseButton
                        variant="ghost"
                        size="icon"
                        aria-label="Próximo passo"
                        title="Próximo passo (j)"
                        :disabled="index >= steps.length - 1"
                        @click="go(steps[index + 1])"
                    >
                        <ChevronDown />
                    </BaseButton>
                </div>
            </div>
        </header>

        <div
            class="grid min-h-0 flex-1 grid-cols-[minmax(15rem,20rem)_minmax(0,1fr)_minmax(16rem,22rem)] divide-x divide-border"
        >
            <section aria-labelledby="script-title" class="flex min-h-0 flex-col bg-surface">
                <div class="flex shrink-0 flex-col gap-3 border-b border-border px-4 py-4">
                    <div class="flex items-baseline justify-between gap-3">
                        <h2 id="script-title" class="font-semibold text-fg">Roteiro</h2>
                        <p class="text-fg-muted tabular-nums">{{ decided }} de {{ steps.length }} decididos</p>
                    </div>
                    <div
                        role="progressbar"
                        aria-label="Progresso da rodada"
                        :aria-valuenow="percent"
                        aria-valuemin="0"
                        aria-valuemax="100"
                        class="h-1.5 overflow-hidden rounded-full bg-selected"
                    >
                        <div
                            class="h-full rounded-full bg-accent transition-[width] duration-200 motion-reduce:transition-none"
                            :style="{ width: `${percent}%` }"
                        />
                    </div>
                    <ul class="flex flex-wrap gap-x-4 gap-y-1 text-fg-muted">
                        <li
                            v-for="item in tally"
                            :key="item.decision"
                            class="flex items-center gap-1.5"
                            :title="decisions[item.decision].label"
                        >
                            <component
                                :is="decisions[item.decision].icon"
                                :class="decisions[item.decision].text"
                                aria-hidden="true"
                            />
                            <span class="tabular-nums">{{ item.count }}</span>
                            <span class="sr-only">{{ decisions[item.decision].label }}</span>
                        </li>
                    </ul>
                </div>
                <div class="min-h-0 flex-1 overflow-y-auto">
                    <StepList :review-id="review.id" :steps="steps" :current-id="step.id" />
                </div>
            </section>

            <section aria-labelledby="step-title" class="flex min-h-0 flex-col">
                <div ref="center" class="min-h-0 flex-1 overflow-y-auto">
                    <div class="mx-auto flex w-full max-w-5xl flex-col gap-5 px-8 py-6">
                        <div class="flex flex-col gap-3">
                            <div class="flex flex-wrap items-center gap-3">
                                <span
                                    class="inline-flex shrink-0 items-center gap-1.5 rounded-md border px-2 py-0.5 text-sm font-medium"
                                    :class="changeTypes[step.change_type].badge"
                                >
                                    <component
                                        :is="changeTypes[step.change_type].icon"
                                        class="size-4"
                                        aria-hidden="true"
                                    />
                                    {{ changeTypes[step.change_type].label }}
                                </span>
                                <span class="rounded-md border border-border px-2 py-0.5 text-sm text-fg-muted">
                                    {{ kindLabel(step) }}
                                </span>
                                <span class="text-fg-muted tabular-nums">
                                    {{ plural(step.lines_changed, 'linha alterada', 'linhas alteradas') }}
                                </span>
                            </div>
                            <h2 id="step-title" class="font-mono text-xl font-semibold break-all text-fg">
                                {{ step.symbol_name ?? step.file_path }}
                            </h2>
                            <p v-if="step.symbol_name" class="font-mono text-code break-all text-fg-muted">
                                {{ step.file_path }}
                            </p>
                        </div>

                        <div class="flex flex-wrap items-center gap-2" role="group" aria-label="Decisão sobre o passo">
                            <button
                                v-for="action in actions"
                                :key="action.decision"
                                type="button"
                                :aria-pressed="step.decision === action.decision"
                                :disabled="!isOpen"
                                class="inline-flex h-8 items-center gap-2 rounded-md border px-3 font-medium transition-colors duration-150 disabled:pointer-events-none disabled:opacity-50"
                                :class="
                                    step.decision === action.decision
                                        ? [decisions[action.decision].active, 'text-fg']
                                        : 'border-border-strong bg-raised text-fg hover:bg-selected'
                                "
                                @click="action.run"
                            >
                                <component
                                    :is="decisions[action.decision].icon"
                                    :class="decisions[action.decision].text"
                                    aria-hidden="true"
                                />
                                {{ action.label }}
                                <KeyboardKey>{{ action.key }}</KeyboardKey>
                            </button>
                            <BaseButton
                                v-if="step.decision !== 'pending'"
                                variant="ghost"
                                :disabled="!isOpen"
                                title="Voltar o passo para pendente"
                                @click="decide('pending')"
                            >
                                <Undo2 aria-hidden="true" />
                                Desfazer
                            </BaseButton>
                        </div>

                        <div
                            v-if="change_request"
                            class="flex gap-3 rounded-xl border px-5 py-4"
                            :class="decisions[step.decision].active"
                        >
                            <MessageSquareText class="mt-0.5 shrink-0 text-fg-muted" aria-hidden="true" />
                            <div class="flex min-w-0 flex-1 flex-col gap-1">
                                <p class="font-medium text-fg">
                                    {{ change_request.kind === 'change' ? 'Alteração pedida' : 'Reversão pedida' }}
                                </p>
                                <p v-if="change_request.body" class="break-words whitespace-pre-wrap text-fg">
                                    {{ change_request.body }}
                                </p>
                                <p v-else class="text-fg-muted">Sem observações.</p>
                            </div>
                        </div>

                        <div
                            v-if="step.kind === 'generated' && !showGenerated"
                            class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-dashed border-border-strong px-5 py-4"
                        >
                            <p class="text-fg-muted">
                                Arquivo gerado, com
                                {{ plural(step.lines_changed, 'linha alterada', 'linhas alteradas') }}.
                            </p>
                            <BaseButton @click="showGenerated = true">Mostrar o diff</BaseButton>
                        </div>
                        <DiffView v-else :diff="diff" :file-path="step.file_path" :language="step.language" />
                    </div>
                </div>

                <form
                    v-if="requestKind"
                    class="flex shrink-0 flex-col gap-3 border-t border-border-strong bg-raised px-8 py-4"
                    @submit.prevent="submitRequest"
                    @keydown.esc.prevent="closeRequest"
                    @keydown.ctrl.enter.prevent="submitRequest"
                    @keydown.meta.enter.prevent="submitRequest"
                >
                    <div class="mx-auto flex w-full max-w-5xl flex-col gap-3">
                        <BaseField
                            :label="requestKind === 'revert' ? 'Pedir reversão (motivo opcional)' : 'Pedir alteração'"
                            :error="bodyError || undefined"
                        >
                            <template #default="{ id, describedBy, invalid }">
                                <BaseTextarea
                                    :id="id"
                                    ref="requestField"
                                    v-model="requestText"
                                    :rows="3"
                                    :aria-describedby="describedBy"
                                    :aria-invalid="invalid"
                                    :placeholder="
                                        requestKind === 'revert'
                                            ? 'Por exemplo: esta função não é necessária.'
                                            : 'Por exemplo: devolva um Result em vez de usar unwrap.'
                                    "
                                />
                            </template>
                        </BaseField>
                        <div class="flex items-center justify-end gap-2">
                            <span class="mr-auto flex items-center gap-1.5 text-fg-subtle">
                                <KeyboardKey>Ctrl</KeyboardKey><KeyboardKey>Enter</KeyboardKey> salva
                                <KeyboardKey>Esc</KeyboardKey> cancela
                            </span>
                            <BaseButton @click="closeRequest">Cancelar</BaseButton>
                            <BaseButton type="submit" variant="primary" :disabled="saving">Salvar pedido</BaseButton>
                        </div>
                    </div>
                </form>
            </section>

            <section
                ref="right"
                aria-label="Explicação do passo"
                class="flex min-h-0 flex-col overflow-y-auto bg-surface p-4"
            >
                <EmptyState title="Sem explicação disponível" description="Este passo ainda não tem uma explicação." />
            </section>
        </div>
    </div>
</template>
