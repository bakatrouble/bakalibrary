<script setup lang="ts">
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import { useQuery } from '@tanstack/vue-query';
    import { computed, ref } from 'vue';
    import { activityOptions, releaseListOptions } from '@/api/queries';
    import {
        ACTIVITY_LIMITS,
        eventActor,
        eventHeadline,
        kindLabel,
        prettyPayload,
    } from '@/model/activity';
    import { EVENT_KINDS } from '@/realtime/invalidation';
    import { formatInstant } from '@/utils/instant';

    const limit = ref<number>(50);
    const releaseId = ref('');
    const kinds = ref<string[]>([]);

    const filters = computed(() => ({
        limit: limit.value,
        releaseId: releaseId.value.length === 0 ? undefined : Number(releaseId.value),
        kinds: kinds.value,
    }));

    const query = useQuery(() => activityOptions(filters.value));
    const releases = useQuery(releaseListOptions({}));
    const events = computed(() => query.data.value ?? []);

    const errorMessage = computed(() =>
        query.error.value instanceof Error
            ? query.error.value.message
            : 'The activity could not be loaded.',
    );

    function toggleKind(kind: string): void {
        kinds.value = kinds.value.includes(kind)
            ? kinds.value.filter((entry) => entry !== kind)
            : [...kinds.value, kind];
    }

    function reset(): void {
        limit.value = 50;
        releaseId.value = '';
        kinds.value = [];
    }
</script>

<template>
    <div class="flex flex-col gap-6">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight">Activity</h1>
            <p class="mt-1 text-sm text-muted">
                The stored event log, newest first. Events that arrive while the page is open reload
                it over the live stream.
            </p>
        </div>

        <section
            aria-label="Filters"
            class="flex flex-col gap-3 rounded-lg border border-default bg-elevated p-4"
        >
            <div class="flex flex-wrap items-end gap-3">
                <label class="flex flex-col gap-1 text-xs text-muted">
                    Page size
                    <select
                        v-model.number="limit"
                        class="rounded-md border border-default bg-default px-2 py-1 text-sm text-default"
                    >
                        <option v-for="size in ACTIVITY_LIMITS" :key="size" :value="size">
                            {{ size }}
                        </option>
                    </select>
                </label>
                <label class="flex flex-col gap-1 text-xs text-muted">
                    Release
                    <select
                        v-model="releaseId"
                        class="max-w-80 rounded-md border border-default bg-default px-2 py-1 text-sm text-default"
                    >
                        <option value="">any release</option>
                        <option
                            v-for="entry in releases.data.value ?? []"
                            :key="entry.id"
                            :value="String(entry.id)"
                        >
                            {{ entry.rel_path }}
                        </option>
                    </select>
                </label>
                <button
                    type="button"
                    class="rounded-md border border-default px-3 py-1 text-xs font-medium"
                    @click="reset"
                >
                    Reset
                </button>
            </div>
            <fieldset class="flex flex-wrap gap-x-4 gap-y-1">
                <legend class="mb-1 text-xs text-muted">Kinds</legend>
                <label
                    v-for="kind in EVENT_KINDS"
                    :key="kind"
                    class="flex items-center gap-1.5 text-xs"
                >
                    <input
                        type="checkbox"
                        class="size-3.5"
                        :checked="kinds.includes(kind)"
                        @change="toggleKind(kind)"
                    >
                    {{ kindLabel(kind) }}
                </label>
            </fieldset>
        </section>

        <p v-if="query.isPending.value" class="text-sm text-muted" role="status">
            Loading the activity…
        </p>

        <div
            v-else-if="query.error.value"
            class="rounded-lg border border-error/40 bg-error/10 p-4 text-sm"
        >
            {{ errorMessage }}
        </div>

        <template v-else>
            <p class="text-sm text-muted">
                {{ events.length }} events
                {{ kinds.length > 0 || releaseId.length > 0 ? 'match these filters' : 'shown' }}
            </p>

            <p
                v-if="events.length === 0"
                class="rounded-lg border border-default bg-elevated p-4 text-sm text-muted"
            >
                Nothing matches these filters.
            </p>

            <ul v-else class="divide-y divide-default rounded-lg border border-default bg-elevated">
                <li v-for="event in events" :key="event.id">
                    <details class="group px-4 py-2 text-sm">
                        <summary class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
                            <span class="text-xs text-muted">{{ formatInstant(event.at) }}</span>
                            <u-badge color="neutral" variant="subtle" :label="event.kind" />
                            <router-link
                                v-if="event.release_id !== undefined"
                                :to="`/releases/${event.release_id}`"
                                class="text-xs text-muted transition-colors hover:text-highlighted"
                            >
                                release #{{ event.release_id }}
                            </router-link>
                            <span v-if="eventHeadline(event).length > 0" class="min-w-0 break-all">
                                {{ eventHeadline(event) }}
                            </span>
                            <span v-if="eventActor(event) !== undefined" class="text-xs text-muted">
                                by {{ eventActor(event) }}
                            </span>
                        </summary>
                        <pre
                            class="mt-2 overflow-x-auto rounded-md bg-default p-3 text-xs"
                        >{{ prettyPayload(event.payload) }}</pre>
                    </details>
                </li>
            </ul>
        </template>
    </div>
</template>
