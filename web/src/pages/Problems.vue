<script setup lang="ts">
    import UAlert from '@nuxt/ui/components/Alert.vue';
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import UButton from '@nuxt/ui/components/Button.vue';
    import ULink from '@nuxt/ui/components/Link.vue';
    import { useQuery, useQueryClient } from '@tanstack/vue-query';
    import { computed, ref } from 'vue';
    import { switchInRelease } from '@/api/actions';
    import { problemsQuery, releaseListOptions } from '@/api/queries';
    import {
        type DuplicateRow,
        duplicateRows,
        failureDetail,
        failurePath,
        problemCounts,
        problemsEmpty,
        reasonLabel,
    } from '@/model/problems';
    import { reportUiError } from '@/telemetry/ui-error';
    import { formatInstant } from '@/utils/instant';

    const client = useQueryClient();
    const problems = useQuery(problemsQuery);
    const releases = useQuery(releaseListOptions({}));

    const switching = ref<number | undefined>();
    const error = ref<string | undefined>();
    const notice = ref<string | undefined>();

    const counts = computed(() =>
        problems.data.value === undefined
            ? { failures: 0, duplicates: 0, conflicts: 0, skipped: 0, orphans: 0 }
            : problemCounts(problems.data.value),
    );
    const empty = computed(
        () => problems.data.value !== undefined && problemsEmpty(problems.data.value),
    );
    const duplicates = computed(() =>
        duplicateRows(problems.data.value?.duplicates ?? [], releases.data.value ?? []),
    );

    const errorMessage = computed(() =>
        problems.error.value instanceof Error
            ? problems.error.value.message
            : 'The problems could not be loaded.',
    );

    async function switchIn(row: DuplicateRow): Promise<void> {
        if (row.duplicateId === undefined) {
            error.value = `No release row carries the path “${row.duplicate}”.`;
            return;
        }
        switching.value = row.duplicateId;
        error.value = undefined;
        notice.value = undefined;
        try {
            await switchInRelease(client, row.duplicateId, row.winnerId);
            notice.value = `“${row.duplicate}” now wins this slot; apply the plan to relink it.`;
        } catch (cause) {
            const message = cause instanceof Error ? cause.message : 'The switch failed.';
            error.value = message;
            reportUiError('problems switch-in', message);
        } finally {
            switching.value = undefined;
        }
    }
</script>

<template>
    <div class="flex flex-col gap-6">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight">Problems</h1>
            <p class="mt-1 text-sm text-muted">
                Everything the library pass cannot settle on its own: provider failures, duplicate
                releases, paths a foreign file blocks, releases the layout skipped, and sidecars no
                video owns.
            </p>
        </div>

        <p v-if="problems.isPending.value" class="text-sm text-muted" role="status">
            Running the linking pass…
        </p>

        <u-alert
            color="error"
            variant="subtle"
            v-else-if="problems.error.value"
            :description="errorMessage"
        />

        <template v-else-if="problems.data.value">
            <p v-if="error" class="rounded-lg border border-error/40 bg-error/10 p-3 text-sm">
                {{ error }}
            </p>
            <p v-else-if="notice" class="rounded-lg border border-default bg-elevated p-3 text-sm">
                {{ notice }}
            </p>

            <p
                v-if="empty"
                class="rounded-lg border border-default bg-elevated p-4 text-sm text-muted"
            >
                Nothing needs attention.
            </p>

            <section
                v-if="counts.failures > 0"
                aria-label="Provider failures"
                class="rounded-lg border border-error/40 bg-elevated"
            >
                <h2 class="border-b border-default px-4 py-2 text-sm font-medium">
                    Provider failures <span class="text-muted">({{ counts.failures }})</span>
                </h2>
                <ul class="divide-y divide-default">
                    <li
                        v-for="event in problems.data.value.failed_events"
                        :key="event.id"
                        class="flex flex-col gap-1 px-4 py-2 text-sm"
                    >
                        <div class="flex flex-wrap items-center gap-2">
                            <span class="text-xs text-muted">{{ formatInstant(event.at) }}</span>
                            <u-link
                                v-if="event.release_id !== undefined"
                                :to="`/releases/${event.release_id}`"
                                class="text-xs text-muted transition-colors hover:text-highlighted"
                            >
                                release #{{ event.release_id }}
                            </u-link>
                            <span v-if="failurePath(event)" class="text-xs break-all text-muted">{{
                                failurePath(event)
                            }}</span>
                        </div>
                        <p class="wrap-break-word">{{ failureDetail(event) }}</p>
                    </li>
                </ul>
            </section>

            <section
                v-if="counts.duplicates > 0"
                aria-label="Duplicate releases"
                class="rounded-lg border border-default bg-elevated"
            >
                <h2 class="border-b border-default px-4 py-2 text-sm font-medium">
                    Duplicate releases <span class="text-muted">({{ counts.duplicates }})</span>
                </h2>
                <ul class="divide-y divide-default">
                    <li
                        v-for="row in duplicates"
                        :key="`${row.slot}:${row.duplicate}`"
                        class="flex flex-wrap items-center gap-x-3 gap-y-2 px-4 py-2 text-sm"
                    >
                        <div class="flex min-w-0 flex-1 flex-col gap-0.5">
                            <p class="font-medium break-all">{{ row.slot }}</p>
                            <p class="text-xs text-muted">
                                <span class="text-default">linked:</span>
                                <u-link
                                    v-if="row.winnerId !== undefined"
                                    :to="`/releases/${row.winnerId}`"
                                    class="break-all transition-colors hover:text-highlighted"
                                >
                                    {{ row.winner }}
                                </u-link>
                                <span v-else class="break-all">{{ row.winner }}</span>
                                · <span class="text-default">duplicate:</span>
                                <u-link
                                    v-if="row.duplicateId !== undefined"
                                    :to="`/releases/${row.duplicateId}`"
                                    class="break-all transition-colors hover:text-highlighted"
                                >
                                    {{ row.duplicate }}
                                </u-link>
                                <span v-else class="break-all">{{ row.duplicate }}</span>
                            </p>
                        </div>
                        <u-badge
                            color="neutral"
                            variant="subtle"
                            :label="reasonLabel(row.reason)"
                        />
                        <u-button
                            color="neutral"
                            variant="outline"
                            size="sm"
                            type="button"
                            :disabled="row.duplicateId === undefined || switching !== undefined"
                            @click="switchIn(row)"
                        >
                            {{ switching === row.duplicateId ? 'Switching…' : 'Switch in' }}
                        </u-button>
                    </li>
                </ul>
            </section>

            <section
                v-if="counts.conflicts > 0"
                aria-label="Conflicts"
                class="rounded-lg border border-warning/40 bg-warning/10 p-4"
            >
                <h2 class="text-sm font-medium">
                    Conflicts <span class="text-muted">({{ counts.conflicts }})</span>
                </h2>
                <ul class="mt-2 flex flex-col gap-1 text-sm">
                    <li v-for="conflict in problems.data.value.conflicts" :key="conflict.path">
                        <span class="break-all">{{ conflict.path }}</span>
                        <span class="text-xs text-muted"> — {{ conflict.reason }}</span>
                    </li>
                </ul>
            </section>

            <section
                v-if="counts.skipped > 0"
                aria-label="Skipped releases"
                class="rounded-lg border border-default bg-elevated p-4"
            >
                <h2 class="text-sm font-medium">
                    Skipped releases <span class="text-muted">({{ counts.skipped }})</span>
                </h2>
                <ul class="mt-2 flex flex-col gap-1 text-sm">
                    <li v-for="entry in problems.data.value.skipped" :key="entry.release_id">
                        <u-link
                            :to="`/releases/${entry.release_id}`"
                            class="break-all transition-colors hover:text-highlighted"
                        >
                            {{ entry.rel_path }}
                        </u-link>
                        <span class="text-xs text-muted"> — {{ entry.reason }}</span>
                    </li>
                </ul>
            </section>

            <section
                v-if="counts.orphans > 0"
                aria-label="Orphan sidecars"
                class="rounded-lg border border-default bg-elevated"
            >
                <h2 class="border-b border-default px-4 py-2 text-sm font-medium">
                    Orphan sidecars <span class="text-muted">({{ counts.orphans }})</span>
                </h2>
                <ul class="divide-y divide-default">
                    <li
                        v-for="orphan in problems.data.value.orphans"
                        :key="orphan.file.id"
                        class="flex flex-wrap items-center gap-x-3 gap-y-1 px-4 py-2 text-sm"
                    >
                        <div class="flex min-w-0 flex-1 flex-col gap-0.5">
                            <p class="break-all">{{ orphan.file.rel_path }}</p>
                            <p class="text-xs text-muted">
                                {{ orphan.release }} · {{ orphan.file.role }}
                            </p>
                        </div>
                        <u-link
                            :to="`/releases/${orphan.release_id}`"
                            class="text-xs text-muted transition-colors hover:text-highlighted"
                        >
                            Open release to move it
                        </u-link>
                    </li>
                </ul>
            </section>
        </template>
    </div>
</template>
