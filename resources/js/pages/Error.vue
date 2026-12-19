<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';
import { ArrowLeft } from '@lucide/vue';

const props = defineProps<{
    error: {
        status: number;
        message: string;
    };
}>();

const messages: Record<number, string> = {
    403: 'Você não tem acesso a esta página.',
    404: 'Página não encontrada.',
    419: 'A página expirou. Recarregue e tente de novo.',
    500: 'Algo deu errado no servidor.',
    503: 'O serviço está indisponível no momento.',
};

const message = messages[props.error.status] ?? props.error.message;
</script>

<template>
    <Head :title="String(error.status)" />

    <div class="flex min-h-screen flex-col items-center justify-center gap-6 px-6">
        <main class="flex items-center gap-4 text-fg-muted">
            <span class="border-r border-border-strong pr-4 font-mono text-lg font-medium text-fg">
                {{ error.status }}
            </span>
            <p class="text-sm">{{ message }}</p>
        </main>
        <Link href="/" class="flex items-center gap-1.5 text-sm text-accent hover:text-accent-hover">
            <ArrowLeft class="size-3.5" />
            Voltar ao início
        </Link>
    </div>
</template>
