import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';
import { LucideProvider } from 'lucide-react';

import { trackPreviousPage } from '@/hooks/usePreviousPage';
import AppLayout from '@/layouts/AppLayout';

trackPreviousPage();

void createInertiaApp({
    serverHead: true,
    title: (title) => (title ? `${title} · review-workspace` : 'review-workspace'),
    layout: (name) => (name === 'Error' ? null : AppLayout),
    withApp: (app) => (
        <LucideProvider size={16} strokeWidth={1.75}>
            {app}
        </LucideProvider>
    ),
    progress: {
        color: 'var(--accent)',
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
