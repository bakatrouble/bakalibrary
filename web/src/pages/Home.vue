<script setup lang="ts">
    import { useQuery } from '@tanstack/vue-query';
    import { computed } from 'vue';
    import { statsQuery } from '@/api/queries';

    const { data, error, isPending } = useQuery(statsQuery);

    const errorMessage = computed(() =>
        error.value instanceof Error
            ? error.value.message
            : 'The server status could not be loaded.',
    );

    const counters = computed(() => {
        if (data.value === undefined) {
            return [];
        }
        return [
            { label: 'Releases', value: data.value.releases },
            { label: 'Files', value: data.value.files },
            { label: 'Queue depth', value: data.value.queue_depth },
            { label: 'Store', value: data.value.store_healthy ? 'healthy' : 'failing' },
        ];
    });

    const recentEvents = computed(() => data.value?.recent_events.slice(0, 6) ?? []);

    const timeFormat = new Intl.DateTimeFormat(undefined, {
        dateStyle: 'short',
        timeStyle: 'medium',
    });

    function formatInstant(value: string): string {
        const instant = new Date(value);
        return Number.isNaN(instant.getTime()) ? value : timeFormat.format(instant);
    }
</script>

<template>
    <div class="flex flex-col gap-6">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight">Overview</h1>
            <p class="mt-1 text-sm text-muted">
                The web app is wired to the running daemon: reads go through the generated client,
                and engine events refresh the caches over Server-Sent Events.
            </p>
        </div>

        <p v-if="isPending" class="text-sm text-muted" role="status">Loading the server status…</p>

        <div v-else-if="error" class="rounded-lg border border-error/40 bg-error/10 p-4 text-sm">
            {{ errorMessage }}
        </div>

        <template v-else-if="data">
            <section aria-label="Counters" class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                <div
                    v-for="counter in counters"
                    :key="counter.label"
                    class="rounded-lg border border-default bg-elevated p-4"
                >
                    <p class="text-xs tracking-wide text-muted uppercase">{{ counter.label }}</p>
                    <p class="mt-1 text-2xl font-semibold">{{ counter.value }}</p>
                </div>
            </section>

            <section
                v-if="data.states.length > 0"
                aria-label="Releases by state"
                class="rounded-lg border border-default bg-elevated p-4"
            >
                <h2 class="text-sm font-medium">Releases by state</h2>
                <ul class="mt-2 flex flex-wrap gap-x-6 gap-y-1 text-sm">
                    <li v-for="state in data.states" :key="state.state" class="text-muted">
                        <span class="text-default">{{ state.state }}</span>
                        {{ state.count }}
                    </li>
                </ul>
            </section>

            <section class="rounded-lg border border-default bg-elevated p-4">
                <h2 class="text-sm font-medium">Latest activity</h2>
                <p v-if="recentEvents.length === 0" class="mt-2 text-sm text-muted">
                    Nothing has happened yet.
                </p>
                <ul v-else class="mt-2 flex flex-col gap-1 text-sm">
                    <li
                        v-for="event in recentEvents"
                        :key="event.id"
                        class="flex flex-wrap items-baseline justify-between gap-2"
                    >
                        <span>{{ event.kind }}</span>
                        <span class="text-xs text-muted">{{ formatInstant(event.at) }}</span>
                    </li>
                </ul>
            </section>
        </template>
    </div>
</template>
