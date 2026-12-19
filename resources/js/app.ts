import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/vue3';

import AppLayout from '@/layouts/AppLayout.vue';

void createInertiaApp({
    serverHead: true,
    title: (title) => (title ? `${title} · review-workspace` : 'review-workspace'),
    layout: (name) => (name === 'Error' ? null : AppLayout),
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
