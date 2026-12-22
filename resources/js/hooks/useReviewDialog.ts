import { createContext, use } from 'react';

type OpenReviewDialog = (repositoryId?: number) => void;

export const ReviewDialogContext = createContext<OpenReviewDialog>(() => {});

/** Opens the new review dialog over the page, on the given repository or on the first one. AppLayout holds the dialog. */
export function useReviewDialog(): OpenReviewDialog {
    return use(ReviewDialogContext);
}
