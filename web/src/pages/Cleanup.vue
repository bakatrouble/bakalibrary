<script setup lang="ts">
    import UAlert from '@nuxt/ui/components/Alert.vue';
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import UButton from '@nuxt/ui/components/Button.vue';
    import UCheckbox from '@nuxt/ui/components/Checkbox.vue';
    import UEmpty from '@nuxt/ui/components/Empty.vue';
    import UTabs from '@nuxt/ui/components/Tabs.vue';
    import { useToast } from '@nuxt/ui/composables/useToast';
    import { useQuery, useQueryClient } from '@tanstack/vue-query';
    import { computed, ref } from 'vue';
    import { purgeTrashItem, restoreTrashItem, trashPaths } from '@/api/actions';
    import type { CleanupRowView, TrashItemView } from '@/api/generated';
    import { cleanupQuery, trashQuery } from '@/api/queries';
    import AppTable from '@/components/AppTable.vue';
    import PageLoader from '@/components/PageLoader.vue';
    import { typeColor } from '@/model/badges';
    import {
        canTrash,
        reasonLabel,
        roleSummary,
        rowKey,
        selectedRows,
        selectionSummary,
    } from '@/model/cleanup';
    import { formatBytes } from '@/model/plan';
    import { reportUiError } from '@/telemetry/ui-error';
    import { formatInstant } from '@/utils/instant';

    const client = useQueryClient();
    const toast = useToast();
    const cleanup = useQuery(cleanupQuery);
    const trash = useQuery(trashQuery);

    const tab = ref<'folders' | 'trash'>('folders');
    const rows = computed(() => cleanup.data.value?.rows ?? []);
    const trashItems = computed(() => trash.data.value ?? []);
    const tabItems = computed(() => [
        { label: `Folders (${rows.value.length})`, value: 'folders' },
        { label: `Trash (${trashItems.value.length})`, value: 'trash' },
    ]);

    const selected = ref<Set<string>>(new Set());
    const expanded = ref<Set<string>>(new Set());
    const confirming = ref(false);
    const busy = ref<string | undefined>();
    const deleting = ref<number | undefined>();
    const confirmDelete = ref<'selected' | 'all' | undefined>();
    const trashSelected = ref<Set<number>>(new Set());
    const error = ref<string | undefined>();

    const enabled = computed(() => cleanup.data.value?.enabled ?? false);
    const chosen = computed(() => selectedRows(rows.value, selected.value));
    const summary = computed(() => selectionSummary(chosen.value));
    const selectableCount = computed(() => rows.value.filter((row) => row.selectable).length);
    const allSelectable = computed(
        () =>
            selectableCount.value > 0 &&
            rows.value
                .filter((row) => row.selectable)
                .every((row) => selected.value.has(rowKey(row))),
    );
    const expandedRows = computed(() =>
        rows.value.filter((row) => expanded.value.has(rowKey(row)) && row.files.length > 0),
    );

    const selectedTrash = computed(() =>
        trashItems.value.filter((item) => trashSelected.value.has(item.id)),
    );
    const allTrashSelected = computed(
        () =>
            trashItems.value.length > 0 &&
            trashItems.value.every((item) => trashSelected.value.has(item.id)),
    );

    const errorMessage = computed(() =>
        cleanup.error.value instanceof Error
            ? cleanup.error.value.message
            : 'The cleanup list could not be loaded.',
    );

    // Each path keeps its details on a second line, as the rows always showed.
    const folderColumns = [
        { id: 'select', header: '' },
        { id: 'path', header: 'Path' },
        { accessorKey: 'kind', header: 'Kind' },
        { id: 'reason', header: 'Reason' },
        { id: 'files', header: 'Files' },
    ];

    const trashColumns = [
        { id: 'select', header: '' },
        { id: 'path', header: 'Path' },
        { id: 'reason', header: 'Reason' },
        { id: 'actions', header: 'Restore or delete' },
    ];

    function toggle(set: Set<string>, key: string): Set<string> {
        const next = new Set(set);
        if (next.has(key)) {
            next.delete(key);
        } else {
            next.add(key);
        }
        return next;
    }

    function clearRows(): void {
        selected.value = new Set();
        confirming.value = false;
    }

    function clearTrash(): void {
        trashSelected.value = new Set();
        confirmDelete.value = undefined;
    }

    function toggleRow(key: string): void {
        selected.value = toggle(selected.value, key);
    }

    function toggleAllRows(): void {
        selected.value = allSelectable.value
            ? new Set()
            : new Set(rows.value.filter((row) => row.selectable).map((row) => rowKey(row)));
    }

    function toggleFiles(key: string): void {
        expanded.value = toggle(expanded.value, key);
    }

    function toggleTrash(id: number): void {
        const next = new Set(trashSelected.value);
        if (next.has(id)) {
            next.delete(id);
        } else {
            next.add(id);
        }
        trashSelected.value = next;
    }

    function toggleAllTrash(): void {
        trashSelected.value = allTrashSelected.value
            ? new Set()
            : new Set(trashItems.value.map((item) => item.id));
    }

    function report(cause: unknown, action: string): void {
        const message = cause instanceof Error ? cause.message : `${action} failed.`;
        error.value = message;
        reportUiError(`cleanup ${action}`, message);
    }

    async function runTrash(): Promise<void> {
        busy.value = 'trash';
        error.value = undefined;
        try {
            const result = await trashPaths(
                client,
                chosen.value.map((row: CleanupRowView) => ({
                    root_id: row.root_id,
                    rel_path: row.rel_path,
                    fingerprint: row.fingerprint,
                })),
            );
            const moved = result.items.length;
            const refused = result.refused
                .map((entry) => `${entry.rel_path}: ${entry.reason}`)
                .join('; ');
            toast.add({
                title:
                    `Moved ${moved} path${moved === 1 ? '' : 's'} to the trash.` +
                    (refused.length > 0 ? ` Refused ${refused}` : ''),
                color: 'success',
            });
            selected.value = new Set();
            confirming.value = false;
        } catch (cause) {
            report(cause, 'move to the trash');
        } finally {
            busy.value = undefined;
        }
    }

    async function restore(id: number): Promise<void> {
        busy.value = `restore-${id}`;
        error.value = undefined;
        try {
            const item = await restoreTrashItem(client, id);
            toast.add({
                title: `Restored “${item.original_rel_path}” to its source root.`,
                color: 'success',
            });
            deleting.value = undefined;
        } catch (cause) {
            report(cause, 'restore');
        } finally {
            busy.value = undefined;
        }
    }

    async function remove(id: number): Promise<void> {
        if (deleting.value !== id) {
            deleting.value = id;
            return;
        }
        busy.value = `purge-${id}`;
        error.value = undefined;
        try {
            const item = await purgeTrashItem(client, id);
            toast.add({ title: `Deleted “${item.original_rel_path}” for good.`, color: 'success' });
            deleting.value = undefined;
        } catch (cause) {
            report(cause, 'delete');
        } finally {
            busy.value = undefined;
        }
    }

    /**
     * Restore or delete each item in turn: the API takes one id per call. A
     * failure is listed and the rest still run.
     */
    async function runBatch(items: TrashItemView[], action: 'restore' | 'delete'): Promise<void> {
        if (items.length === 0) {
            return;
        }
        busy.value = 'batch';
        error.value = undefined;
        let done = 0;
        const failed: string[] = [];
        for (const item of items) {
            try {
                if (action === 'restore') {
                    await restoreTrashItem(client, item.id);
                } else {
                    await purgeTrashItem(client, item.id);
                }
                done += 1;
            } catch (cause) {
                const reason = cause instanceof Error ? cause.message : 'failed';
                failed.push(`${item.original_rel_path}: ${reason}`);
            }
        }
        const verb = action === 'restore' ? 'Restored' : 'Deleted';
        toast.add({ title: `${verb} ${done} of ${items.length}.`, color: 'success' });
        if (failed.length > 0) {
            error.value = failed.join('; ');
            reportUiError(`cleanup batch ${action}`, error.value);
        }
        trashSelected.value = new Set();
        confirmDelete.value = undefined;
        busy.value = undefined;
    }

    /** The first press asks; the second press on the same scope deletes. */
    function askDelete(scope: 'selected' | 'all'): void {
        if (confirmDelete.value !== scope) {
            confirmDelete.value = scope;
            return;
        }
        void runBatch(scope === 'selected' ? selectedTrash.value : trashItems.value, 'delete');
    }
</script>

<template>
    <div class="flex flex-col gap-6">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight">Video-less folders</h1>
            <p class="mt-1 text-sm text-muted">
                Release folders with no video after the ignore rules, and loose sidecars no loose
                video owns. Moving a path puts it in the trash on the same mount; nothing is deleted
                until the purge date or an explicit delete.
            </p>
        </div>

        <page-loader v-if="cleanup.isPending.value" label="Scanning the source roots…" />

        <u-alert
            v-else-if="cleanup.error.value"
            color="error"
            variant="subtle"
            :description="errorMessage"
        />

        <template v-else>
            <u-tabs v-model="tab" :items="tabItems" :content="false" aria-label="Cleanup" />

            <u-alert v-if="error" color="error" variant="subtle" :description="error" />

            <u-alert
                v-if="!enabled"
                color="warning"
                variant="subtle"
                description="Cleanup is off: cleanup.enabled is false, or the startup rename probe could not reach the trash folder. The list is read-only and the source mount can stay read-only."
            />

            <template v-if="tab === 'folders'">
                <u-empty
                    v-if="rows.length === 0"
                    description="No folder is video-less after the ignore rules and the minimum age."
                />

                <template v-else>
                    <app-table
                        :data="rows"
                        :columns="folderColumns"
                        :bar-active="chosen.length > 0"
                    >
                        <template #bar>
                            <p class="text-sm">
                                {{ summary.count }} selected, {{ summary.files }} files,
                                {{ summary.size }}.
                            </p>
                            <div class="ml-auto flex items-center gap-2">
                                <u-button
                                    color="neutral"
                                    variant="solid"
                                    size="sm"
                                    type="button"
                                    :disabled="!canTrash(enabled, chosen) || busy !== undefined"
                                    @click="confirming = true"
                                >
                                    Move {{ summary.count }} to the trash…
                                </u-button>
                                <u-button
                                    color="neutral"
                                    variant="outline"
                                    size="sm"
                                    type="button"
                                    :disabled="busy !== undefined"
                                    @click="clearRows"
                                >
                                    Clear selection
                                </u-button>
                            </div>
                        </template>
                        <template #path-cell="{ row }">
                            <div class="min-w-0">
                                <p class="font-medium break-all">{{ row.original.rel_path }}</p>
                                <p class="text-xs break-all text-muted">
                                    {{ row.original.root }} · {{ formatBytes(row.original.size) }} ·
                                    {{ row.original.file_count }} file{{
                                        row.original.file_count === 1 ? '' : 's'
                                    }}
                                    <template v-if="roleSummary(row.original.roles)">
                                        · {{ roleSummary(row.original.roles) }}
                                    </template>
                                    · last changed {{ formatInstant(row.original.last_changed) }}
                                </p>
                            </div>
                        </template>
                        <template #select-header>
                            <u-checkbox
                                :model-value="allSelectable"
                                aria-label="Select every selectable row"
                                @update:model-value="toggleAllRows"
                            />
                        </template>
                        <template #select-cell="{ row }">
                            <u-checkbox
                                :model-value="selected.has(rowKey(row.original))"
                                :disabled="!row.original.selectable"
                                :aria-label="`Select ${row.original.rel_path}`"
                                @update:model-value="toggleRow(rowKey(row.original))"
                            />
                        </template>
                        <template #reason-cell="{ row }">
                            <u-badge
                                :color="typeColor(row.original.reason)"
                                variant="subtle"
                                :label="reasonLabel(row.original.reason)"
                            />
                        </template>
                        <template #files-cell="{ row }">
                            <u-button
                                v-if="row.original.files.length > 0"
                                color="neutral"
                                variant="ghost"
                                size="sm"
                                type="button"
                                :aria-expanded="expanded.has(rowKey(row.original))"
                                @click="toggleFiles(rowKey(row.original))"
                            >
                                {{ row.original.file_count }}
                                {{ expanded.has(rowKey(row.original)) ? 'hide' : 'show' }}
                            </u-button>
                            <span v-else class="text-muted">{{ row.original.file_count }}</span>
                        </template>
                    </app-table>

                    <section
                        v-for="row in expandedRows"
                        :key="rowKey(row)"
                        :aria-label="`Files of ${row.rel_path}`"
                        class="rounded-lg border border-default bg-elevated p-4"
                    >
                        <p class="text-sm font-medium break-all">{{ row.rel_path }}</p>
                        <ul class="mt-2 flex flex-col gap-0.5 text-xs text-muted">
                            <li
                                v-for="file in row.files"
                                :key="file.rel_path"
                                class="flex flex-wrap justify-between gap-2"
                            >
                                <span class="break-all">{{ file.rel_path }}</span>
                                <span class="whitespace-nowrap">
                                    {{ file.role }} · {{ formatBytes(file.size) }}
                                </span>
                            </li>
                        </ul>
                    </section>

                    <section
                        v-if="confirming && chosen.length > 0"
                        aria-label="Confirm move to trash"
                        class="rounded-lg border border-default bg-elevated p-4"
                    >
                        <div class="flex flex-col gap-2">
                            <p class="text-sm">
                                These paths will be renamed into the trash folder:
                            </p>
                            <ul class="flex flex-col gap-1 text-xs">
                                <li v-for="row in chosen" :key="rowKey(row)" class="break-all">
                                    {{ row.root }}/{{ row.rel_path }} — {{ formatBytes(row.size) }}
                                </li>
                            </ul>
                            <p class="text-xs text-warning">
                                If the torrent is still loaded in qBittorrent, the client will
                                report its files as missing. Removing the torrent there is a
                                separate step.
                            </p>
                            <div class="flex flex-wrap items-center gap-2">
                                <u-button
                                    color="neutral"
                                    variant="solid"
                                    size="sm"
                                    type="button"
                                    :disabled="busy !== undefined"
                                    :loading="busy === 'trash'"
                                    @click="runTrash"
                                >
                                    {{ busy === 'trash' ? 'Moving…' : 'Move to trash' }}
                                </u-button>
                                <u-button
                                    color="neutral"
                                    variant="outline"
                                    size="sm"
                                    type="button"
                                    :disabled="busy !== undefined"
                                    @click="confirming = false"
                                >
                                    Cancel
                                </u-button>
                            </div>
                        </div>
                    </section>
                </template>
            </template>

            <template v-else>
                <page-loader v-if="trash.isPending.value" label="Loading the trash…" />
                <u-empty v-else-if="trashItems.length === 0" description="The trash is empty." />
                <template v-else>
                    <app-table
                        :data="trashItems"
                        :columns="trashColumns"
                        :bar-active="selectedTrash.length > 0"
                    >
                        <template #actions-header>
                            <div class="flex flex-wrap justify-end gap-2">
                                <u-button
                                    :loading="busy === 'batch'"
                                    color="neutral"
                                    variant="solid"
                                    size="sm"
                                    type="button"
                                    :disabled="busy !== undefined || !enabled"
                                    @click="runBatch(trashItems, 'restore')"
                                >
                                    Restore all
                                </u-button>
                                <u-button
                                    :loading="busy === 'batch'"
                                    color="error"
                                    variant="solid"
                                    size="sm"
                                    type="button"
                                    :disabled="busy !== undefined || !enabled"
                                    @click="askDelete('all')"
                                >
                                    {{
                                        confirmDelete === 'all'
                                            ? `Confirm delete all ${trashItems.length}`
                                            : 'Delete all'
                                    }}
                                </u-button>
                                <u-button
                                    v-if="confirmDelete !== undefined"
                                    color="neutral"
                                    variant="ghost"
                                    size="sm"
                                    type="button"
                                    @click="confirmDelete = undefined"
                                >
                                    Cancel
                                </u-button>
                            </div>
                        </template>
                        <template #bar>
                            <span class="text-sm">{{ selectedTrash.length }} selected</span>
                            <div class="ml-auto flex items-center gap-2">
                                <u-button
                                    :loading="busy === 'batch'"
                                    color="neutral"
                                    variant="outline"
                                    size="sm"
                                    type="button"
                                    :disabled="busy !== undefined || !enabled"
                                    @click="runBatch(selectedTrash, 'restore')"
                                >
                                    Restore selected
                                </u-button>
                                <u-button
                                    :loading="busy === 'batch'"
                                    color="error"
                                    variant="outline"
                                    size="sm"
                                    type="button"
                                    :disabled="busy !== undefined || !enabled"
                                    @click="askDelete('selected')"
                                >
                                    {{
                                        confirmDelete === 'selected'
                                            ? `Confirm delete ${selectedTrash.length}`
                                            : 'Delete selected'
                                    }}
                                </u-button>
                                <u-button
                                    color="neutral"
                                    variant="outline"
                                    size="sm"
                                    type="button"
                                    @click="clearTrash"
                                >
                                    Clear selection
                                </u-button>
                            </div>
                        </template>
                        <template #path-cell="{ row }">
                            <div class="min-w-0">
                                <p class="font-medium break-all">
                                    {{ row.original.original_rel_path }}
                                </p>
                                <p class="text-xs break-all text-muted">
                                    {{ row.original.file_count }} file{{
                                        row.original.file_count === 1 ? '' : 's'
                                    }}
                                    · {{ formatBytes(row.original.size) }} · trashed
                                    {{ formatInstant(row.original.trashed_at) }} · purge after
                                    {{ formatInstant(row.original.purge_after) }}
                                </p>
                            </div>
                        </template>
                        <template #select-header>
                            <u-checkbox
                                :model-value="allTrashSelected"
                                aria-label="Select every trashed path"
                                @update:model-value="toggleAllTrash"
                            />
                        </template>
                        <template #select-cell="{ row }">
                            <u-checkbox
                                :model-value="trashSelected.has(row.original.id)"
                                :aria-label="`Select ${row.original.original_rel_path}`"
                                @update:model-value="toggleTrash(row.original.id)"
                            />
                        </template>
                        <template #reason-cell="{ row }">
                            <u-badge
                                :color="typeColor(row.original.reason)"
                                variant="subtle"
                                :label="reasonLabel(row.original.reason)"
                            />
                        </template>
                        <template #actions-cell="{ row }">
                            <div class="flex flex-wrap justify-end gap-2">
                                <u-button
                                    color="neutral"
                                    variant="outline"
                                    size="sm"
                                    type="button"
                                    :disabled="busy !== undefined || !enabled"
                                    :loading="busy === `restore-${row.original.id}`"
                                    @click="restore(row.original.id)"
                                >
                                    {{
                                        busy === `restore-${row.original.id}`
                                            ? 'Restoring…'
                                            : 'Restore'
                                    }}
                                </u-button>
                                <u-button
                                    color="error"
                                    variant="outline"
                                    size="sm"
                                    type="button"
                                    :disabled="busy !== undefined || !enabled"
                                    :loading="busy === `purge-${row.original.id}`"
                                    @click="remove(row.original.id)"
                                >
                                    {{
                                        busy === `purge-${row.original.id}`
                                            ? 'Deleting…'
                                            : deleting === row.original.id
                                              ? 'Confirm delete'
                                              : 'Delete now'
                                    }}
                                </u-button>
                                <u-button
                                    v-if="deleting === row.original.id"
                                    color="neutral"
                                    variant="ghost"
                                    size="sm"
                                    type="button"
                                    @click="deleting = undefined"
                                >
                                    Cancel
                                </u-button>
                            </div>
                        </template>
                    </app-table>
                </template>
            </template>
        </template>
    </div>
</template>
