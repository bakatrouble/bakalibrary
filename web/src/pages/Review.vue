<script setup lang="ts">
    import { useQuery } from '@tanstack/vue-query';
    import { computed, ref } from 'vue';
    import { reviewQuery } from '@/api/queries';
    import ReviewCard from '@/components/ReviewCard.vue';

    const { data, error, isPending } = useQuery(reviewQuery);

    const items = computed(() => data.value?.items ?? []);
    const errorMessage = computed(() =>
        error.value instanceof Error
            ? error.value.message
            : 'The review queue could not be loaded.',
    );

    // The release picked on the left. When it leaves the queue, the first
    // remaining item takes its place.
    const picked = ref<number | undefined>();
    const selected = computed(() => {
        const found = items.value.find((item) => item.release.id === picked.value);
        return found ?? items.value[0];
    });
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

        <div v-else class="grid items-start gap-6 lg:grid-cols-[18rem_minmax(0,1fr)]">
            <nav aria-label="Releases to review" class="flex flex-col gap-1">
                <button
                    v-for="item in items"
                    :key="item.release.id"
                    type="button"
                    :aria-current="item.release.id === selected?.release.id ? 'true' : undefined"
                    class="rounded-md px-3 py-2 text-left text-sm break-all hover:bg-elevated aria-current:bg-elevated aria-current:font-medium"
                    @click="picked = item.release.id"
                >
                    {{ item.release.rel_path }}
                </button>
            </nav>

            <review-card v-if="selected" :key="selected.release.id" :item="selected" />
        </div>
    </div>
</template>
