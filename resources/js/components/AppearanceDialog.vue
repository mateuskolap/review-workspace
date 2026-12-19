<script setup lang="ts">
import { Monitor, Moon, Sun } from '@lucide/vue';
import { computed } from 'vue';

import BaseModal from '@/components/BaseModal.vue';
import BaseSwitch from '@/components/BaseSwitch.vue';
import RadioCard from '@/components/RadioCard.vue';
import SegmentedControl from '@/components/SegmentedControl.vue';
import { type Appearance, codeFonts, codeSizes, themes, uiFonts, useAppearance } from '@/composables/useAppearance';

const open = defineModel<boolean>('open', { required: true });

const { appearance, update } = useAppearance();

const icons = { system: Monitor, light: Sun, dark: Moon };
const themeOptions = themes.map((theme) => ({ ...theme, icon: icons[theme.value] }));

const theme = preference('theme');
const fontUi = preference('fontUi');
const fontCode = preference('fontCode');
const codeSize = preference('codeSize');

const ligatures = computed({
    get: () => appearance.value.ligatures === 'on',
    set: (value: boolean) => update({ ligatures: value ? 'on' : 'off' }),
});

const codeSample = ['fn is_ready(step: &Step) -> bool {', '    step.status != Status::Pending && step.score >= 0', '}'];

function preference<K extends keyof Appearance>(key: K) {
    return computed({
        get: () => appearance.value[key],
        set: (value: Appearance[K]) => update({ [key]: value }),
    });
}
</script>

<template>
    <BaseModal
        v-model:open="open"
        title="Aparência"
        description="As preferências ficam salvas neste navegador."
        width="lg"
    >
        <div class="flex flex-col gap-6">
            <section class="flex flex-col gap-2.5">
                <h3 class="text-sm font-medium text-fg-muted">Tema</h3>
                <SegmentedControl v-model="theme" name="theme" label="Tema" :options="themeOptions" />
            </section>

            <section class="flex flex-col gap-2.5">
                <h3 class="text-sm font-medium text-fg-muted">Fonte da interface</h3>
                <div class="grid gap-2 sm:grid-cols-3">
                    <RadioCard
                        v-for="font in uiFonts"
                        :key="font.value"
                        v-model="fontUi"
                        name="font-ui"
                        :value="font.value"
                        :label="font.label"
                    >
                        <span :data-font-ui="font.value" class="font-sans text-2xl text-fg">Aa</span>
                        <span :data-font-ui="font.value" class="font-sans text-sm text-fg-muted">
                            Revisão guiada, passo a passo.
                        </span>
                    </RadioCard>
                </div>
            </section>

            <section class="flex flex-col gap-2.5">
                <h3 class="text-sm font-medium text-fg-muted">Fonte do código</h3>
                <div class="grid gap-2 sm:grid-cols-3">
                    <RadioCard
                        v-for="font in codeFonts"
                        :key="font.value"
                        v-model="fontCode"
                        name="font-code"
                        :value="font.value"
                        :label="font.label"
                    >
                        <code :data-font-code="font.value" class="font-mono text-sm text-fg"
                            >=&gt; != &gt;= -&gt; ::</code
                        >
                        <span v-if="font.note" class="text-xs text-fg-subtle">{{ font.note }}</span>
                    </RadioCard>
                </div>

                <h3 class="mt-2 text-sm font-medium text-fg-muted">Tamanho do código</h3>
                <SegmentedControl v-model="codeSize" name="code-size" label="Tamanho do código" :options="codeSizes" />

                <pre
                    class="mt-1 overflow-x-auto rounded-lg border border-border bg-canvas px-4 py-3 font-mono text-code text-fg"
                ><code v-for="line in codeSample" :key="line" class="block">{{ line }}</code></pre>
            </section>

            <section class="border-t border-border pt-5">
                <BaseSwitch v-model="ligatures">
                    <span class="text-base font-medium text-fg">Ligaduras no código</span>
                    <span class="text-sm text-fg-muted">
                        Combina sequências como <code class="font-mono [font-variant-ligatures:none]">=&gt;</code> e
                        <code class="font-mono [font-variant-ligatures:none]">!=</code> em um único símbolo, quando a
                        fonte permite.
                    </span>
                </BaseSwitch>
            </section>
        </div>
    </BaseModal>
</template>
