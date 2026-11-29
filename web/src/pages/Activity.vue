<script setup lang="ts">
    import UAlert from '@nuxt/ui/components/Alert.vue';
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import UButton from '@nuxt/ui/components/Button.vue';
    import UEmpty from '@nuxt/ui/components/Empty.vue';
    import ULink from '@nuxt/ui/components/Link.vue';
    import UPagination from '@nuxt/ui/components/Pagination.vue';
    import USelect from '@nuxt/ui/components/Select.vue';
    import USelectMenu from '@nuxt/ui/components/SelectMenu.vue';
    import { useQuery } from '@tanstack/vue-query';
    import { computed, ref, watch } from 'vue';
    import type { EventView } from '@/api/generated';
    import { activityOptions, releaseListOptions } from '@/api/queries';
    import AppTable from '@/components/AppTable.vue';
    import {
        ACTIVITY_LIMITS,
        eventActor,
        eventHeadline,
        kindLabel,
        prettyPayload,
    } from '@/model/activity';
    import { typeColor } from '@/model/badges';
    import { EVENT_KINDS } from '@/realtime/invalidation';
    import { formatInstant } from '@/utils/instant';

    // A select cannot take an empty value, so "any" stands for no release.
    const ANY = 'any';

    const limit = ref<(typeof ACTIVITY_LIMITS)[number]>(50);
    const releaseId = ref('');
    const kinds = ref<(typeof EVENT_KINDS)[number][]>([]);
    /** The cursors of the pages before this one: the last event id of each. */
    const cursors = ref<number[]>([]);
    const expandedId = ref<number | undefined>();

    const filters = computed(() => ({
        limit: limit.value,
        releaseId: releaseId.value.length === 0 ? undefined : Number(releaseId.value),
        kinds: kinds.value,
        before: cursors.value.at(-1),
    }));

    const query = useQuery(() => activityOptions(filters.value));
    const releases = useQuery(releaseListOptions({}));
    const events = computed<EventView[]>(() => query.data.value ?? []);
    const canGoNext = computed(() => events.value.length === limit.value);
    const pageNumber = computed(() => cursors.value.length + 1);
    const expandedEvent = computed(() =>
        events.value.find((event) => event.id === expandedId.value),
    );

    // A new filter or page size starts again from the newest event.
    watch([limit, releaseId, kinds], () => {
        cursors.value = [];
        expandedId.value = undefined;
    });

    const errorMessage = computed(() =>
        query.error.value instanceof Error
            ? query.error.value.message
            : 'The activity could not be loaded.',
    );

    const releaseChoice = computed({
        get: () => releaseId.value || ANY,
        set: (value: string) => {
            releaseId.value = value === ANY ? '' : value;
        },
    });
    const limitItems = ACTIVITY_LIMITS.map((size) => ({ label: String(size), value: size }));
    const releaseItems = computed(() => [
        { label: 'any release', value: ANY },
        ...(releases.data.value ?? []).map((entry) => ({
            label: entry.rel_path,
            value: String(entry.id),
        })),
    ]);
    const kindItems = EVENT_KINDS.map((kind) => ({ label: kindLabel(kind), value: kind }));

    const columns = [
        { id: 'at', header: 'Time' },
        { id: 'kind', header: 'Kind' },
        { id: 'release', header: 'Release' },
        { id: 'subject', header: 'Subject' },
        { id: 'actor', header: 'By' },
        { id: 'payload', header: '' },
    ];

    function nextPage(): void {
        const last = events.value.at(-1);
        if (last !== undefined && canGoNext.value) {
            cursors.value = [...cursors.value, last.id];
            expandedId.value = undefined;
        }
    }

    /**
     * The cursor API has no page numbers: a page is reached by stepping forward
     * from the last page loaded, or by going back to any page already passed.
     */
    function goToPage(page: number): void {
        if (page < pageNumber.value) {
            cursors.value = cursors.value.slice(0, Math.max(0, page - 1));
            expandedId.value = undefined;
        } else if (page === pageNumber.value + 1) {
            nextPage();
        }
    }

    // The total covers the pages loaded so far and the next one, when there is one.
    const pageTotal = computed(() => (pageNumber.value + (canGoNext.value ? 1 : 0)) * limit.value);

    function reset(): void {
        limit.value = 50;
        releaseId.value = '';
        kinds.value = [];
    }

    function togglePayload(id: number): void {
        expandedId.value = expandedId.value === id ? undefined : id;
    }
</script>

<template>
    <div class="flex flex-col gap-6">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight">Activity</h1>
            <p class="mt-1 text-sm text-muted">
                The stored event log, newest first. Events that arrive while the page is open reload
                it over the live stream. Filter by kind or release in the column headers.
            </p>
        </div>

        <div class="flex flex-wrap items-end gap-3">
            <u-form-field label="Page size">
                <u-select v-model="limit" :items="limitItems" class="w-24" />
            </u-form-field>
            <u-button color="neutral" variant="outline" size="sm" type="button" @click="reset">
                Reset filters
            </u-button>
            <div class="ml-auto flex items-center gap-2">
                <u-pagination
                    :page="pageNumber"
                    :total="pageTotal"
                    :items-per-page="limit"
                    :disabled="query.isFetching.value"
                    @update:page="goToPage"
                />
            </div>
        </div>

        <p v-if="query.isPending.value" class="text-sm text-muted" role="status">
            Loading the activity…
        </p>

        <u-alert
            v-else-if="query.error.value"
            color="error"
            variant="subtle"
            :description="errorMessage"
        />

        <u-empty v-else-if="events.length === 0" description="Nothing matches these filters." />

        <app-table :data="events" :columns="columns">
            <template #kind-header>
                <div class="flex flex-col gap-1">
                    <span>Kind</span>
                    <u-select-menu
                        v-model="kinds"
                        :items="kindItems"
                        value-key="value"
                        multiple
                        placeholder="any kind"
                        class="w-44 font-normal"
                    />
                </div>
            </template>
            <template #release-header>
                <div class="flex flex-col gap-1">
                    <span>Release</span>
                    <u-select
                        v-model="releaseChoice"
                        :items="releaseItems"
                        class="w-56 font-normal"
                    />
                </div>
            </template>
            <template #at-cell="{ row }">
                <span class="whitespace-nowrap text-muted">{{
                    formatInstant(row.original.at)
                }}</span>
            </template>
            <template #kind-cell="{ row }">
                <u-badge
                    :color="typeColor(row.original.kind.split('.')[0])"
                    variant="subtle"
                    :label="row.original.kind"
                />
            </template>
            <template #release-cell="{ row }">
                <u-link
                    v-if="row.original.release_id !== undefined"
                    :to="`/releases/${row.original.release_id}`"
                    class="text-xs text-muted transition-colors hover:text-highlighted"
                >
                    #{{ row.original.release_id }}
                </u-link>
                <span v-else class="text-muted">—</span>
            </template>
            <template #subject-cell="{ row }">
                <span class="break-all">{{ eventHeadline(row.original) }}</span>
            </template>
            <template #actor-cell="{ row }">
                <span class="text-xs text-muted">{{ eventActor(row.original) ?? '—' }}</span>
            </template>
            <template #payload-cell="{ row }">
                <u-button
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    type="button"
                    :aria-expanded="expandedId === row.original.id"
                    @click="togglePayload(row.original.id)"
                >
                    {{ expandedId === row.original.id ? 'Hide' : 'Payload' }}
                </u-button>
            </template>
        </app-table>

        <section
            v-if="expandedEvent !== undefined"
            aria-label="Event payload"
            class="rounded-lg border border-default bg-elevated p-4"
        >
            <p class="text-sm font-medium">{{ expandedEvent.kind }} · #{{ expandedEvent.id }}</p>
            <pre class="mt-2 overflow-x-auto rounded-md bg-default p-3 text-xs">{{
                prettyPayload(expandedEvent.payload)
            }}</pre>
        </section>
    </div>
</template>
