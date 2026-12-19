import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/vue3';
import { LUCIDE_CONTEXT } from '@lucide/vue';

import { trackPreviousPage } from '@/composables/usePreviousPage';
import AppLayout from '@/layouts/AppLayout.vue';

trackPreviousPage();

void createInertiaApp({
    serverHead: true,
    title: (title) => (title ? `${title} · review-workspace` : 'review-workspace'),
    layout: (name) => (name === 'Error' ? null : AppLayout),
    withApp: (app) => {
        app.provide(LUCIDE_CONTEXT, { size: 16, strokeWidth: 1.75 });
    },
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
