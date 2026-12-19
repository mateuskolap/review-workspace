import { Monitor, Moon, Sun } from 'lucide-react';

import BaseModal from '@/components/BaseModal';
import BaseSwitch from '@/components/BaseSwitch';
import RadioCard from '@/components/RadioCard';
import SegmentedControl from '@/components/SegmentedControl';
import { codeFonts, codeSizes, themes, uiFonts, useAppearance } from '@/hooks/useAppearance';

interface Props {
    open: boolean;
    onOpenChange: (open: boolean) => void;
}

const icons = { system: Monitor, light: Sun, dark: Moon };
const themeOptions = themes.map((theme) => ({ ...theme, icon: icons[theme.value] }));

const codeSample = ['fn is_ready(step: &Step) -> bool {', '    step.status != Status::Pending && step.score >= 0', '}'];

export default function AppearanceDialog({ open, onOpenChange }: Props) {
    const { appearance, update } = useAppearance();

    return (
        <BaseModal
            open={open}
            onOpenChange={onOpenChange}
            title="Aparência"
            description="As preferências ficam salvas neste navegador."
            width="lg"
        >
            <div className="flex flex-col gap-6">
                <section className="flex flex-col gap-2.5">
                    <h3 className="text-sm font-medium text-fg-muted">Tema</h3>
                    <SegmentedControl
                        name="theme"
                        label="Tema"
                        options={themeOptions}
                        value={appearance.theme}
                        onChange={(theme) => update({ theme })}
                    />
                </section>

                <section className="flex flex-col gap-2.5">
                    <h3 className="text-sm font-medium text-fg-muted">Fonte da interface</h3>
                    <div className="grid gap-2 sm:grid-cols-3">
                        {uiFonts.map((font) => (
                            <RadioCard
                                key={font.value}
                                name="font-ui"
                                value={font.value}
                                label={font.label}
                                checked={appearance.fontUi === font.value}
                                onChange={(fontUi) => update({ fontUi })}
                            >
                                <span data-font-ui={font.value} className="font-sans text-2xl text-fg">
                                    Aa
                                </span>
                                <span data-font-ui={font.value} className="font-sans text-sm text-fg-muted">
                                    Revisão guiada, passo a passo.
                                </span>
                            </RadioCard>
                        ))}
                    </div>
                </section>

                <section className="flex flex-col gap-2.5">
                    <h3 className="text-sm font-medium text-fg-muted">Fonte do código</h3>
                    <div className="grid gap-2 sm:grid-cols-3">
                        {codeFonts.map((font) => (
                            <RadioCard
                                key={font.value}
                                name="font-code"
                                value={font.value}
                                label={font.label}
                                checked={appearance.fontCode === font.value}
                                onChange={(fontCode) => update({ fontCode })}
                            >
                                <code data-font-code={font.value} className="font-mono text-sm text-fg">
                                    {'=> != >= -> ::'}
                                </code>
                                {font.note && <span className="text-xs text-fg-subtle">{font.note}</span>}
                            </RadioCard>
                        ))}
                    </div>

                    <h3 className="mt-2 text-sm font-medium text-fg-muted">Tamanho do código</h3>
                    <SegmentedControl
                        name="code-size"
                        label="Tamanho do código"
                        options={codeSizes}
                        value={appearance.codeSize}
                        onChange={(codeSize) => update({ codeSize })}
                    />

                    <pre className="mt-1 overflow-x-auto rounded-lg border border-border bg-canvas px-4 py-3 font-mono text-code text-fg">
                        {codeSample.map((line) => (
                            <code key={line} className="block">
                                {line}
                            </code>
                        ))}
                    </pre>
                </section>

                <section className="border-t border-border pt-5">
                    <BaseSwitch
                        checked={appearance.ligatures === 'on'}
                        onChange={(checked) => update({ ligatures: checked ? 'on' : 'off' })}
                    >
                        <span className="text-base font-medium text-fg">Ligaduras no código</span>
                        <span className="text-sm text-fg-muted">
                            Combina sequências como{' '}
                            <code className="font-mono [font-variant-ligatures:none]">{'=>'}</code> e{' '}
                            <code className="font-mono [font-variant-ligatures:none]">!=</code> em um único símbolo,
                            quando a fonte permite.
                        </span>
                    </BaseSwitch>
                </section>
            </div>
        </BaseModal>
    );
}
