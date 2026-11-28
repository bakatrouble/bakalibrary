<script setup lang="ts">
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import { useQuery } from '@tanstack/vue-query';
    import { computed } from 'vue';
    import { statsQuery } from '@/api/queries';
    import { formatInstant } from '@/utils/instant';

    const { data, error, isPending } = useQuery(statsQuery);

    const errorMessage = computed(() =>
        error.value instanceof Error ? error.value.message : 'The dashboard could not be loaded.',
    );

    const stateLinks = computed(() => data.value?.states ?? []);

    const counters = computed(() => {
        if (data.value === undefined) {
            return [];
        }
        return [
            { label: 'Releases', value: String(data.value.releases) },
            { label: 'Files', value: String(data.value.files) },
            { label: 'Queued', value: String(data.value.queue_depth) },
            { label: 'Store', value: data.value.store_healthy ? 'healthy' : 'failing' },
        ];
    });

    const watcher = computed(() => {
        if (data.value === undefined) {
            return [];
        }
        const rows = [
            { label: 'Store', value: data.value.store_healthy ? 'answering' : 'not answering' },
            { label: 'Queue depth', value: String(data.value.queue_depth) },
            { label: 'Last scan', value: formatInstant(data.value.last_scan_at) || 'never' },
        ];
        if (data.value.last_rescan !== undefined) {
            rows.push({
                label: 'Last full rescan',
                value: formatInstant(data.value.last_rescan.at),
            });
        }
        if (data.value.last_sync !== undefined) {
            rows.push({ label: 'Last apply', value: formatInstant(data.value.last_sync.at) });
        }
        return rows;
    });

    const recentEvents = computed(() => data.value?.recent_events.slice(0, 8) ?? []);
</script>

<template>
    <div class="flex flex-col gap-6">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight">Dashboard</h1>
            <p class="mt-1 text-sm text-muted">
                Counts, watcher health and the newest activity. Engine events refresh this page over
                Server-Sent Events.
            </p>
        </div>

        <p v-if="isPending" class="text-sm text-muted" role="status">Loading the dashboard…</p>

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

            <div class="grid gap-4 lg:grid-cols-2">
                <section
                    aria-label="Releases by state"
                    class="rounded-lg border border-default bg-elevated p-4"
                >
                    <h2 class="text-sm font-medium">Releases by state</h2>
                    <ul class="mt-2 flex flex-col gap-1 text-sm">
                        <li
                            v-for="state in stateLinks"
                            :key="state.state"
                            class="flex items-baseline justify-between gap-2"
                        >
                            <router-link
                                :to="{ path: '/releases', query: { state: state.state } }"
                                class="text-muted transition-colors hover:text-highlighted"
                            >
                                {{ state.state }}
                            </router-link>
                            <span class="font-medium">{{ state.count }}</span>
                        </li>
                    </ul>
                </section>

                <section
                    aria-label="Watcher health"
                    class="rounded-lg border border-default bg-elevated p-4"
                >
                    <h2 class="text-sm font-medium">Watcher</h2>
                    <dl class="mt-2 flex flex-col gap-1 text-sm">
                        <div
                            v-for="row in watcher"
                            :key="row.label"
                            class="flex items-baseline justify-between gap-2"
                        >
                            <dt class="text-muted">{{ row.label }}</dt>
                            <dd>{{ row.value }}</dd>
                        </div>
                    </dl>
                    <p class="mt-3 text-xs text-muted">
                        Orphans, conflicts and duplicate releases live on the
                        <router-link
                            to="/problems"
                            class="text-highlighted transition-colors hover:text-muted"
                        >
                            Problems
                        </router-link>
                        page, which runs the linking pass.
                    </p>
                </section>
            </div>

            <section
                aria-label="Provider budgets"
                class="rounded-lg border border-default bg-elevated p-4"
            >
                <h2 class="text-sm font-medium">Provider budgets</h2>
                <p v-if="data.budgets.length === 0" class="mt-2 text-sm text-muted">
                    No provider is configured.
                </p>
                <ul v-else class="mt-2 flex flex-wrap gap-x-6 gap-y-1 text-sm">
                    <li v-for="budget in data.budgets" :key="budget.provider">
                        <span class="text-muted">{{ budget.provider }}</span>
                        {{ budget.limit_per_minute ?? 'not paced' }}
                    </li>
                </ul>
            </section>

            <section
                aria-label="Latest activity"
                class="rounded-lg border border-default bg-elevated p-4"
            >
                <div class="flex items-baseline justify-between gap-2">
                    <h2 class="text-sm font-medium">Latest activity</h2>
                    <router-link
                        to="/activity"
                        class="text-xs text-muted transition-colors hover:text-highlighted"
                    >
                        Full log
                    </router-link>
                </div>
                <p v-if="recentEvents.length === 0" class="mt-2 text-sm text-muted">
                    Nothing has happened yet.
                </p>
                <ul v-else class="mt-2 flex flex-col gap-1 text-sm">
                    <li
                        v-for="event in recentEvents"
                        :key="event.id"
                        class="flex flex-wrap items-baseline justify-between gap-2"
                    >
                        <span class="flex min-w-0 items-baseline gap-2">
                            <u-badge color="neutral" variant="subtle" :label="event.kind" />
                            <router-link
                                v-if="event.release_id !== undefined"
                                :to="`/releases/${event.release_id}`"
                                class="text-muted transition-colors hover:text-highlighted"
                            >
                                release #{{ event.release_id }}
                            </router-link>
                        </span>
                        <span class="text-xs text-muted">{{ formatInstant(event.at) }}</span>
                    </li>
                </ul>
            </section>
        </template>
    </div>
</template>
