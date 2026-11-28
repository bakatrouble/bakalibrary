<script setup lang="ts">
    import { useQuery } from '@tanstack/vue-query';
    import { computed } from 'vue';
    import { reviewQuery } from '@/api/queries';
    import ReviewCard from '@/components/ReviewCard.vue';

    const { data, error, isPending } = useQuery(reviewQuery);

    const items = computed(() => data.value?.items ?? []);
    const errorMessage = computed(() =>
        error.value instanceof Error
            ? error.value.message
            : 'The review queue could not be loaded.',
    );
</script>

<template>
    <div class="flex flex-col gap-6">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight">Review queue</h1>
            <p class="mt-1 text-sm text-muted">
                Releases the matcher would not accept on its own. Accept a candidate, pin a provider
                entry found by hand, or force the kind, season and episode offset.
            </p>
        </div>

        <p v-if="isPending" class="text-sm text-muted" role="status">Loading the queue…</p>

        <div v-else-if="error" class="rounded-lg border border-error/40 bg-error/10 p-4 text-sm">
            {{ errorMessage }}
        </div>

        <p
            v-else-if="items.length === 0"
            class="rounded-lg border border-default bg-elevated p-4 text-sm text-muted"
        >
            Nothing needs a decision.
        </p>

        <div v-else class="flex flex-col gap-4">
            <review-card v-for="item in items" :key="item.release.id" :item="item" />
        </div>
    </div>
</template>
