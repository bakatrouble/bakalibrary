<script setup lang="ts">
    import UAlert from '@nuxt/ui/components/Alert.vue';
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import UCard from '@nuxt/ui/components/Card.vue';
    import ULink from '@nuxt/ui/components/Link.vue';
    import { useQuery } from '@tanstack/vue-query';
    import { computed } from 'vue';
    import { statsQuery } from '@/api/queries';
    import PageLoader from '@/components/PageLoader.vue';
    import { typeColor } from '@/model/badges';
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

        <page-loader v-if="isPending" label="Loading the dashboard…" />

        <u-alert color="error" variant="subtle" v-else-if="error" :description="errorMessage" />

        <template v-else-if="data">
            <section aria-label="Counters" class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                <u-card v-for="counter in counters" :key="counter.label">
                    <p class="text-xs tracking-wide text-muted uppercase">{{ counter.label }}</p>
                    <p class="mt-1 text-2xl font-semibold">{{ counter.value }}</p>
                </u-card>
            </section>

            <div class="grid gap-4 lg:grid-cols-2">
                <u-card aria-label="Releases by state">
                    <h2 class="text-sm font-medium">Releases by state</h2>
                    <ul class="mt-2 flex flex-col gap-1 text-sm">
                        <li
                            v-for="state in stateLinks"
                            :key="state.state"
                            class="flex items-baseline justify-between gap-2"
                        >
                            <u-link
                                :to="{ path: '/releases', query: { state: state.state } }"
                                class="text-muted transition-colors hover:text-highlighted"
                            >
                                {{ state.state }}
                            </u-link>
                            <span class="font-medium">{{ state.count }}</span>
                        </li>
                    </ul>
                </u-card>

                <u-card aria-label="Watcher health">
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
                        <u-link
                            to="/problems"
                            class="text-highlighted transition-colors hover:text-muted"
                        >
                            Problems
                        </u-link>
                        page, which runs the linking pass.
                    </p>
                </u-card>
            </div>

            <u-card aria-label="Provider budgets">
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
            </u-card>

            <u-card aria-label="Latest activity">
                <div class="flex items-baseline justify-between gap-2">
                    <h2 class="text-sm font-medium">Latest activity</h2>
                    <u-link
                        to="/activity"
                        class="text-xs text-muted transition-colors hover:text-highlighted"
                    >
                        Full log
                    </u-link>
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
                            <u-badge
                                :color="typeColor(event.kind.split('.')[0])"
                                variant="subtle"
                                :label="event.kind"
                            />
                            <u-link
                                v-if="event.release_id !== undefined"
                                :to="`/releases/${event.release_id}`"
                                class="text-muted transition-colors hover:text-highlighted"
                            >
                                release #{{ event.release_id }}
                            </u-link>
                        </span>
                        <span class="text-xs text-muted">{{ formatInstant(event.at) }}</span>
                    </li>
                </ul>
            </u-card>
        </template>
    </div>
</template>
