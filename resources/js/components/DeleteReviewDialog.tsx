import { router } from '@inertiajs/react';

import BaseModal, { BaseModalClose } from '@/components/BaseModal';
import { toast } from '@/components/liquid-glass/glass-toast';
import { isPatchOnly, reviewTitle } from '@/reviews';
import type { Review } from '@/types/models';

interface Props {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    /** The review to delete; kept after the dialog closes, so its title doesn't change while it fades out. */
    review: Review | null;
}

/** Asks before deleting a review for good; the server then goes to the list the review was in. */
export default function DeleteReviewDialog({ open, onOpenChange, review }: Props) {
    /** Resolves once the server answers, so the dialog's button stays pending until then. */
    function remove(): Promise<void> {
        return new Promise((resolve) => {
            if (!review) {
                resolve();

                return;
            }

            router.delete(`/reviews/${review.id}`, {
                preserveScroll: true,
                onSuccess: () => toast.success('Revisão excluída.'),
                onError: (errors) => toast.error(errors.review ?? 'Não foi possível excluir a revisão.'),
                onFinish: () => resolve(),
            });
        });
    }

    return (
        <BaseModal
            alert
            open={open}
            onOpenChange={onOpenChange}
            title="Excluir esta revisão?"
            description={
                <>
                    A revisão{' '}
                    {review &&
                        (isPatchOnly(review) ? (
                            <strong className="font-medium break-words">{reviewTitle(review)}</strong>
                        ) : (
                            <code className="font-mono break-all">{reviewTitle(review)}</code>
                        ))}{' '}
                    sai do painel com as rodadas, as decisões, os pedidos e as conversas. Não dá para desfazer. O
                    repositório, as branches e a sessão do agente não mudam.
                </>
            }
            footer={
                <>
                    <BaseModalClose>Cancelar</BaseModalClose>
                    <BaseModalClose variant="primary" action={remove}>
                        Excluir
                    </BaseModalClose>
                </>
            }
        />
    );
}
