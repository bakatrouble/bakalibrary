<script setup lang="ts">
    import UAlert from '@nuxt/ui/components/Alert.vue';
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import UButton from '@nuxt/ui/components/Button.vue';
    import UCheckboxGroup from '@nuxt/ui/components/CheckboxGroup.vue';
    import UCollapsible from '@nuxt/ui/components/Collapsible.vue';
    import UEmpty from '@nuxt/ui/components/Empty.vue';
    import UFormField from '@nuxt/ui/components/FormField.vue';
    import ULink from '@nuxt/ui/components/Link.vue';
    import USelect from '@nuxt/ui/components/Select.vue';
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
    import { typeColor } from '@/model/badges';
    import { EVENT_KINDS } from '@/realtime/invalidation';
    import { formatInstant } from '@/utils/instant';

    const limit = ref<(typeof ACTIVITY_LIMITS)[number]>(50);
    const releaseId = ref('');
    const kinds = ref<(typeof EVENT_KINDS)[number][]>([]);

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

    // A select cannot take an empty value, so "any" stands for no release.
    const ANY = 'any';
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
                <u-form-field label="Page size">
                    <u-select v-model="limit" :items="limitItems" class="w-24" />
                </u-form-field>
                <u-form-field label="Release">
                    <u-select v-model="releaseChoice" :items="releaseItems" class="max-w-80" />
                </u-form-field>
                <u-button color="neutral" variant="outline" size="sm" type="button" @click="reset">
                    Reset
                </u-button>
            </div>
            <u-form-field label="Kinds">
                <u-checkbox-group
                    v-model="kinds"
                    :items="kindItems"
                    orientation="horizontal"
                    :ui="{ fieldset: 'flex flex-wrap gap-x-4 gap-y-1' }"
                />
            </u-form-field>
        </section>

        <p v-if="query.isPending.value" class="text-sm text-muted" role="status">
            Loading the activity…
        </p>

        <u-alert
            color="error"
            variant="subtle"
            v-else-if="query.error.value"
            :description="errorMessage"
        />

        <template v-else>
            <p class="text-sm text-muted">
                {{ events.length }} events
                {{ kinds.length > 0 || releaseId.length > 0 ? 'match these filters' : 'shown' }}
            </p>

            <u-empty v-if="events.length === 0" description="Nothing matches these filters." />

            <ul v-else class="divide-y divide-default rounded-lg border border-default bg-elevated">
                <li v-for="event in events" :key="event.id">
                    <u-collapsible class="px-4 py-2 text-sm">
                        <div class="flex cursor-pointer flex-wrap items-baseline gap-x-3 gap-y-1">
                            <span class="text-xs text-muted">{{ formatInstant(event.at) }}</span>
                            <u-badge
                                :color="typeColor(event.kind.split('.')[0])"
                                variant="subtle"
                                :label="event.kind"
                            />
                            <u-link
                                v-if="event.release_id !== undefined"
                                :to="`/releases/${event.release_id}`"
                                class="text-xs text-muted transition-colors hover:text-highlighted"
                            >
                                release #{{ event.release_id }}
                            </u-link>
                            <span v-if="eventHeadline(event).length > 0" class="min-w-0 break-all">
                                {{ eventHeadline(event) }}
                            </span>
                            <span v-if="eventActor(event) !== undefined" class="text-xs text-muted">
                                by {{ eventActor(event) }}
                            </span>
                        </div>
                        <template #content>
                            <pre
                                class="mt-2 overflow-x-auto rounded-md bg-default p-3 text-xs"
                            >{{ prettyPayload(event.payload) }}</pre>
                        </template>
                    </u-collapsible>
                </li>
            </ul>
        </template>
    </div>
</template>
