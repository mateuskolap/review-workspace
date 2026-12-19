import { Switch } from '@/components/liquid-glass/controls/Switch';

interface Props {
    checked: boolean;
    onChange: (checked: boolean) => void;
    label: string;
    description?: string;
}

/** An on/off setting that takes effect at once, drawn by Liquid Glass. */
export default function BaseSwitch({ checked, onChange, label, description }: Props) {
    return <Switch checked={checked} onChange={onChange} label={label} description={description} labelSide="left" />;
}
