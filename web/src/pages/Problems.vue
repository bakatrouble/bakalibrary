<script setup lang="ts">
    import UAlert from '@nuxt/ui/components/Alert.vue';
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import UButton from '@nuxt/ui/components/Button.vue';
    import UEmpty from '@nuxt/ui/components/Empty.vue';
    import ULink from '@nuxt/ui/components/Link.vue';
    import UTable from '@nuxt/ui/components/Table.vue';
    import { useQuery, useQueryClient } from '@tanstack/vue-query';
    import { computed, ref } from 'vue';
    import { switchInRelease } from '@/api/actions';
    import { problemsQuery, releaseListOptions } from '@/api/queries';
    import { typeColor } from '@/model/badges';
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

    const duplicateColumns = [
        { accessorKey: 'slot', header: 'Slot' },
        { id: 'winner', header: 'Linked' },
        { id: 'duplicate', header: 'Duplicate' },
        { id: 'reason', header: 'Reason' },
        { id: 'action', header: '' },
    ];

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

            <u-empty v-if="empty" description="Nothing needs attention." />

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
                <u-table :data="duplicates" :columns="duplicateColumns" class="rounded-b-lg">
                    <template #winner-cell="{ row }">
                        <u-link
                            v-if="row.original.winnerId !== undefined"
                            :to="`/releases/${row.original.winnerId}`"
                            class="break-all transition-colors hover:text-highlighted"
                        >
                            {{ row.original.winner }}
                        </u-link>
                        <span v-else class="break-all">{{ row.original.winner }}</span>
                    </template>
                    <template #duplicate-cell="{ row }">
                        <u-link
                            v-if="row.original.duplicateId !== undefined"
                            :to="`/releases/${row.original.duplicateId}`"
                            class="break-all transition-colors hover:text-highlighted"
                        >
                            {{ row.original.duplicate }}
                        </u-link>
                        <span v-else class="break-all">{{ row.original.duplicate }}</span>
                    </template>
                    <template #reason-cell="{ row }">
                        <u-badge
                            :color="typeColor(row.original.reason)"
                            variant="subtle"
                            :label="reasonLabel(row.original.reason)"
                        />
                    </template>
                    <template #action-cell="{ row }">
                        <u-button
                            color="neutral"
                            variant="outline"
                            size="sm"
                            type="button"
                            :disabled="
                                row.original.duplicateId === undefined || switching !== undefined
                            "
                            @click="switchIn(row.original)"
                        >
                            {{
                                switching === row.original.duplicateId ? 'Switching…' : 'Switch in'
                            }}
                        </u-button>
                    </template>
                </u-table>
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
                        <u-button
                            :to="`/releases/${orphan.release_id}`"
                            color="neutral"
                            variant="outline"
                            size="sm"
                        >
                            Open release
                        </u-button>
                    </li>
                </ul>
            </section>
        </template>
    </div>
</template>
