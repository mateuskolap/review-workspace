import { useForm } from '@inertiajs/react';
import { useEffect, useId, useState } from 'react';

import BaseModal, { BaseModalClose } from '@/components/BaseModal';
import PatchField, { noPatch, type PatchText } from '@/components/PatchField';

interface Props {
    reviewId: number;
    /** The number of the round the patch opens. */
    number: number;
    open: boolean;
    onOpenChange: (open: boolean) => void;
}

/** Opens the next round of a review of a patch, with the new version of it. */
export default function NextPatchDialog({ reviewId, number, open, onOpenChange }: Props) {
    const formId = useId();
    const [patch, setPatch] = useState<PatchText>(noPatch);
    const form = useForm({ patch: '' });

    useEffect(() => {
        if (open) {
            setPatch(noPatch);
            form.clearErrors();
        }
        // oxlint-disable-next-line react-hooks/exhaustive-deps -- starts over only when the dialog opens
    }, [open]);

    return (
        <BaseModal
            open={open}
            onOpenChange={onOpenChange}
            width="lg"
            scrollable={false}
            title={`Abrir a rodada ${number}`}
            description="Traga o patch com a mudança inteira já corrigida, feito a partir do mesmo código que o anterior. A rodada mostra só o que mudou entre os dois."
            footer={
                <>
                    <BaseModalClose>Cancelar</BaseModalClose>
                    <BaseModalClose
                        variant="primary"
                        type="submit"
                        {...{ form: formId }}
                        loading={form.processing}
                        disabled={patch.text.trim() === ''}
                    >
                        {form.processing ? 'Abrindo…' : `Abrir a rodada ${number}`}
                    </BaseModalClose>
                </>
            }
        >
            <form
                id={formId}
                className="py-1"
                noValidate
                onSubmit={(event) => {
                    event.preventDefault();
                    form.transform(() => ({ patch: patch.text }));
                    form.post(`/reviews/${reviewId}/rounds`, { onSuccess: () => onOpenChange(false) });
                }}
            >
                <PatchField
                    label="Novo patch"
                    hint="Do git format-patch, do git diff ou do diff -u."
                    error={form.errors.patch}
                    value={patch}
                    onChange={(value) => {
                        form.clearErrors();
                        setPatch(value);
                    }}
                />
            </form>
        </BaseModal>
    );
}
