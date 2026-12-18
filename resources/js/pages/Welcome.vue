<script setup lang="ts">
import { Head } from '@inertiajs/vue3';

defineProps<{
    laravelVersion: string;
}>();
</script>

<template>
    <Head title="review-workspace" />

    <div class="flex min-h-screen items-center justify-center bg-[#FDFDFC] px-6 text-[#1b1b18]">
        <main class="max-w-xl space-y-4">
            <h1 class="text-3xl font-semibold">review-workspace</h1>
            <p class="text-[#706f6c]">
                Revisão de código guiada pela sua IA local: um roteiro passo a passo, em ordem de dependência, com a
                explicação de cada alteração.
            </p>
            <p class="text-xs text-[#706f6c]">Laravel for Rust {{ laravelVersion }}</p>
        </main>
    </div>
</template>
