<script setup lang="ts">
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import { useQuery, useQueryClient } from '@tanstack/vue-query';
    import { computed, ref } from 'vue';
    import { purgeTrashItem, restoreTrashItem, trashPaths } from '@/api/actions';
    import { cleanupQuery, trashQuery } from '@/api/queries';
    import CleanupRow from '@/components/CleanupRow.vue';
    import { canTrash, reasonLabel, rowKey, selectedRows, selectionSummary } from '@/model/cleanup';
    import { formatBytes } from '@/model/plan';
    import { reportUiError } from '@/telemetry/ui-error';
    import { formatInstant } from '@/utils/instant';

    const client = useQueryClient();
    const cleanup = useQuery(cleanupQuery);
    const trash = useQuery(trashQuery);

    const tab = ref<'folders' | 'trash'>('folders');
    const selected = ref<Set<string>>(new Set());
    const expanded = ref<Set<string>>(new Set());
    const confirming = ref(false);
    const busy = ref<string | undefined>();
    const deleting = ref<number | undefined>();
    const error = ref<string | undefined>();
    const notice = ref<string | undefined>();

    const rows = computed(() => cleanup.data.value?.rows ?? []);
    const enabled = computed(() => cleanup.data.value?.enabled ?? false);
    const chosen = computed(() => selectedRows(rows.value, selected.value));
    const summary = computed(() => selectionSummary(chosen.value));
    const trashItems = computed(() => trash.data.value ?? []);
    const selectableCount = computed(() => rows.value.filter((row) => row.selectable).length);
    const folderCount = computed(() => rows.value.filter((row) => row.kind === 'folder').length);

    const errorMessage = computed(() =>
        cleanup.error.value instanceof Error
            ? cleanup.error.value.message
            : 'The cleanup list could not be loaded.',
    );

    function toggle(set: Set<string>, key: string): Set<string> {
        const next = new Set(set);
        if (next.has(key)) {
            next.delete(key);
        } else {
            next.add(key);
        }
        return next;
    }

    function toggleRow(key: string): void {
        selected.value = toggle(selected.value, key);
    }

    function toggleFiles(key: string): void {
        expanded.value = toggle(expanded.value, key);
    }

    function report(cause: unknown, action: string): void {
        const message = cause instanceof Error ? cause.message : `${action} failed.`;
        error.value = message;
        reportUiError(`cleanup ${action}`, message);
    }

    async function runTrash(): Promise<void> {
        busy.value = 'trash';
        error.value = undefined;
        notice.value = undefined;
        try {
            const result = await trashPaths(
                client,
                chosen.value.map((row) => ({
                    root_id: row.root_id,
                    rel_path: row.rel_path,
                    fingerprint: row.fingerprint,
                })),
            );
            const moved = result.items.length;
            const refused = result.refused
                .map((entry) => `${entry.rel_path}: ${entry.reason}`)
                .join('; ');
            notice.value =
                `Moved ${moved} path${moved === 1 ? '' : 's'} to the trash.` +
                (refused.length > 0 ? ` Refused ${refused}` : '');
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
        notice.value = undefined;
        try {
            const item = await restoreTrashItem(client, id);
            notice.value = `Restored “${item.original_rel_path}” to its source root.`;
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
        notice.value = undefined;
        try {
            const item = await purgeTrashItem(client, id);
            notice.value = `Deleted “${item.original_rel_path}” for good.`;
            deleting.value = undefined;
        } catch (cause) {
            report(cause, 'delete');
        } finally {
            busy.value = undefined;
        }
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

        <p v-if="cleanup.isPending.value" class="text-sm text-muted" role="status">
            Scanning the source roots…
        </p>

        <div
            v-else-if="cleanup.error.value"
            class="rounded-lg border border-error/40 bg-error/10 p-4 text-sm"
        >
            {{ errorMessage }}
        </div>

        <template v-else>
            <div class="flex flex-wrap items-center gap-2" role="tablist" aria-label="Cleanup">
                <button
                    type="button"
                    role="tab"
                    :aria-selected="tab === 'folders'"
                    class="rounded-md border px-3 py-1.5 text-sm"
                    :class="
                        tab === 'folders'
                            ? 'border-default bg-elevated font-medium'
                            : 'border-transparent text-muted'
                    "
                    @click="tab = 'folders'"
                >
                    Folders ({{ rows.length }})
                </button>
                <button
                    type="button"
                    role="tab"
                    :aria-selected="tab === 'trash'"
                    class="rounded-md border px-3 py-1.5 text-sm"
                    :class="
                        tab === 'trash'
                            ? 'border-default bg-elevated font-medium'
                            : 'border-transparent text-muted'
                    "
                    @click="tab = 'trash'"
                >
                    Trash ({{ trashItems.length }})
                </button>
            </div>

            <p v-if="error" class="rounded-lg border border-error/40 bg-error/10 p-3 text-sm">
                {{ error }}
            </p>
            <p v-else-if="notice" class="rounded-lg border border-default bg-elevated p-3 text-sm">
                {{ notice }}
            </p>

            <p
                v-if="!enabled"
                class="rounded-lg border border-warning/40 bg-warning/10 p-4 text-sm"
                role="status"
            >
                Cleanup is off: <code class="font-mono text-xs">cleanup.enabled</code> is false, or
                the startup rename probe could not reach the trash folder. The list is read-only and
                the source mount can stay read-only.
            </p>

            <template v-if="tab === 'folders'">
                <p
                    v-if="rows.length === 0"
                    class="rounded-lg border border-default bg-elevated p-4 text-sm text-muted"
                >
                    No folder is video-less after the ignore rules and the minimum age.
                </p>

                <template v-else>
                    <p class="text-xs text-muted">
                        {{ folderCount }} folder{{ folderCount === 1 ? '' : 's' }} and
                        {{ rows.length - folderCount }} loose file{{
                            rows.length - folderCount === 1 ? '' : 's'
                        }}
                        offered; {{ selectableCount }} selectable.
                    </p>

                    <section
                        aria-label="Cleanup rows"
                        class="rounded-lg border border-default bg-elevated"
                    >
                        <ul class="divide-y divide-default">
                            <cleanup-row
                                v-for="row in rows"
                                :key="rowKey(row)"
                                :row="row"
                                :selected="selected.has(rowKey(row))"
                                :expanded="expanded.has(rowKey(row))"
                                @select="toggleRow(rowKey(row))"
                                @files="toggleFiles(rowKey(row))"
                            />
                        </ul>
                    </section>

                    <section
                        v-if="chosen.length > 0"
                        aria-label="Trash selection"
                        class="rounded-lg border border-default bg-elevated p-4"
                    >
                        <p class="text-sm">
                            {{ summary.count }} selected, {{ summary.files }} files,
                            {{ summary.size }}.
                        </p>
                        <p v-if="!confirming" class="mt-2">
                            <button
                                type="button"
                                class="rounded-md bg-inverted px-3 py-1.5 text-xs font-medium text-inverted disabled:opacity-50"
                                :disabled="!canTrash(enabled, chosen) || busy !== undefined"
                                @click="confirming = true"
                            >
                                Move {{ summary.count }} to the trash…
                            </button>
                        </p>
                        <div v-else class="mt-2 flex flex-col gap-2">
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
                                <button
                                    type="button"
                                    class="rounded-md bg-inverted px-3 py-1.5 text-xs font-medium text-inverted disabled:opacity-50"
                                    :disabled="busy !== undefined"
                                    @click="runTrash"
                                >
                                    {{ busy === 'trash' ? 'Moving…' : 'Move to trash' }}
                                </button>
                                <button
                                    type="button"
                                    class="rounded-md border border-default px-3 py-1.5 text-xs font-medium disabled:opacity-50"
                                    :disabled="busy !== undefined"
                                    @click="confirming = false"
                                >
                                    Cancel
                                </button>
                            </div>
                        </div>
                    </section>
                </template>
            </template>

            <template v-else>
                <p v-if="trash.isPending.value" class="text-sm text-muted" role="status">
                    Loading the trash…
                </p>
                <p
                    v-else-if="trashItems.length === 0"
                    class="rounded-lg border border-default bg-elevated p-4 text-sm text-muted"
                >
                    The trash is empty.
                </p>
                <section
                    v-else
                    aria-label="Trashed paths"
                    class="rounded-lg border border-default bg-elevated"
                >
                    <ul class="divide-y divide-default">
                        <li
                            v-for="item in trashItems"
                            :key="item.id"
                            class="flex flex-wrap items-center gap-x-3 gap-y-2 px-4 py-2 text-sm"
                        >
                            <div class="min-w-0 flex-1">
                                <p class="font-medium break-all">{{ item.original_rel_path }}</p>
                                <p class="text-xs text-muted">
                                    {{ item.file_count }} file{{ item.file_count === 1 ? '' : 's' }}
                                    · {{ formatBytes(item.size) }} · trashed
                                    {{ formatInstant(item.trashed_at) }} · purge after
                                    {{ formatInstant(item.purge_after) }}
                                </p>
                            </div>
                            <u-badge
                                color="neutral"
                                variant="subtle"
                                :label="reasonLabel(item.reason)"
                            />
                            <button
                                type="button"
                                class="rounded-md border border-default px-3 py-1 text-xs font-medium disabled:opacity-50"
                                :disabled="busy !== undefined || !enabled"
                                @click="restore(item.id)"
                            >
                                {{ busy === `restore-${item.id}` ? 'Restoring…' : 'Restore' }}
                            </button>
                            <button
                                type="button"
                                class="rounded-md border border-error/50 px-3 py-1 text-xs font-medium text-error disabled:opacity-50"
                                :disabled="busy !== undefined || !enabled"
                                @click="remove(item.id)"
                            >
                                {{
                                    busy === `purge-${item.id}`
                                        ? 'Deleting…'
                                        : deleting === item.id
                                          ? 'Confirm delete'
                                          : 'Delete now'
                                }}
                            </button>
                            <button
                                v-if="deleting === item.id"
                                type="button"
                                class="text-xs text-muted"
                                @click="deleting = undefined"
                            >
                                Cancel
                            </button>
                        </li>
                    </ul>
                </section>
            </template>
        </template>
    </div>
</template>
