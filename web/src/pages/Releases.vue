<script setup lang="ts">
    import { useQuery, useQueryClient } from '@tanstack/vue-query';
    import { computed, ref, watch } from 'vue';
    import { useRoute } from 'vue-router';
    import { rematchReleases } from '@/api/actions';
    import { type ReleaseFilters, releaseListOptions, sourcesQuery } from '@/api/queries';
    import { reportUiError } from '@/telemetry/ui-error';

    const STATES = ['pending', 'matched', 'review', 'ignored', 'empty'] as const;
    const KINDS = ['anime', 'movie', 'show'] as const;

    const route = useRoute();
    const qDraft = ref('');
    const q = ref('');
    const state = ref(typeof route.query.state === 'string' ? route.query.state : '');
    const kind = ref('');
    const root = ref('');

    // The Dashboard links a state count here; following another count while
    // the page is open moves the filter too.
    watch(
        () => route.query.state,
        (value) => {
            state.value = typeof value === 'string' ? value : '';
        },
    );

    const sources = useQuery(sourcesQuery);

    const filters = computed<ReleaseFilters>(() => {
        const value: ReleaseFilters = {};
        if (q.value.length > 0) {
            value.q = q.value;
        }
        if (state.value.length > 0) {
            value.state = state.value;
        }
        if (kind.value.length > 0) {
            value.kind = kind.value;
        }
        if (root.value.length > 0) {
            value.rootId = Number(root.value);
        }
        return value;
    });

    const releases = useQuery(() => releaseListOptions(filters.value));
    const items = computed(() => releases.data.value ?? []);
    const errorMessage = computed(() =>
        releases.error.value instanceof Error
            ? releases.error.value.message
            : 'The releases could not be loaded.',
    );

    const client = useQueryClient();
    const selected = ref<number[]>([]);
    const rematching = ref(false);
    const actionError = ref<string | undefined>();
    const actionNotice = ref<string | undefined>();

    function toggle(id: number): void {
        selected.value = selected.value.includes(id)
            ? selected.value.filter((value) => value !== id)
            : [...selected.value, id];
    }

    async function rematchSelected(): Promise<void> {
        const ids = [...selected.value];
        if (ids.length === 0) {
            return;
        }
        rematching.value = true;
        actionError.value = undefined;
        actionNotice.value = undefined;
        try {
            const report = await rematchReleases(client, ids);
            const failures = report.failures.length;
            actionNotice.value =
                failures === 0
                    ? `Matched ${report.releases.length} ${report.releases.length === 1 ? 'release' : 'releases'} again.`
                    : `Matched ${report.releases.length} again; ${failures} failed: ${report.failures[0]?.reason ?? ''}`;
            selected.value = [];
        } catch (cause) {
            const message =
                cause instanceof Error ? cause.message : 'The releases could not be matched again.';
            actionError.value = message;
            reportUiError('releases re-match', message);
        } finally {
            rematching.value = false;
        }
    }

    function rootLabel(path: string): string {
        const segments = path.replace(/\/+$/, '').split('/');
        return segments.at(-1) ?? path;
    }

    function submit(): void {
        q.value = qDraft.value.trim();
    }

    function reset(): void {
        qDraft.value = '';
        q.value = '';
        state.value = '';
        kind.value = '';
        root.value = '';
    }

    const timeFormat = new Intl.DateTimeFormat(undefined, {
        dateStyle: 'short',
        timeStyle: 'short',
    });

    function formatInstant(value: string): string {
        const instant = new Date(value);
        return Number.isNaN(instant.getTime()) ? value : timeFormat.format(instant);
    }
</script>

<template>
    <div class="flex flex-col gap-6">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight">Releases</h1>
            <p class="mt-1 text-sm text-muted">
                Every folder the watcher found. Open one to see its files, episode map and sidecar
                links, and to re-key a file or move a sidecar.
            </p>
        </div>

        <form
            class="grid gap-3 rounded-lg border border-default bg-elevated p-4 sm:grid-cols-2 lg:grid-cols-5"
            @submit.prevent="submit"
        >
            <label class="flex flex-col gap-1 text-xs text-muted lg:col-span-2">
                Path contains
                <input
                    v-model="qDraft"
                    type="search"
                    class="rounded-md border border-default bg-default px-2 py-1 text-sm text-default"
                    placeholder="Release path"
                >
            </label>
            <label class="flex flex-col gap-1 text-xs text-muted">
                State
                <select
                    v-model="state"
                    class="rounded-md border border-default bg-default px-2 py-1 text-sm text-default"
                >
                    <option value="">any state</option>
                    <option v-for="value in STATES" :key="value" :value="value">{{ value }}</option>
                </select>
            </label>
            <label class="flex flex-col gap-1 text-xs text-muted">
                Kind
                <select
                    v-model="kind"
                    class="rounded-md border border-default bg-default px-2 py-1 text-sm text-default"
                >
                    <option value="">any kind</option>
                    <option v-for="value in KINDS" :key="value" :value="value">{{ value }}</option>
                </select>
            </label>
            <label class="flex flex-col gap-1 text-xs text-muted">
                Source root
                <select
                    v-model="root"
                    class="rounded-md border border-default bg-default px-2 py-1 text-sm text-default"
                >
                    <option value="">any root</option>
                    <option
                        v-for="entry in sources.data.value ?? []"
                        :key="entry.id"
                        :value="String(entry.id)"
                    >
                        {{ rootLabel(entry.path) }}
                    </option>
                </select>
            </label>
            <div class="flex gap-2 sm:col-span-2 lg:col-span-5">
                <button
                    type="submit"
                    class="rounded-md bg-inverted px-3 py-1.5 text-xs font-medium text-inverted"
                >
                    Search
                </button>
                <button
                    type="button"
                    class="rounded-md border border-default px-3 py-1.5 text-xs font-medium"
                    @click="reset"
                >
                    Reset
                </button>
                <p class="self-center text-xs text-muted">
                    A kind filter reads the match, so unmatched releases drop out.
                </p>
            </div>
        </form>

        <p v-if="releases.isPending.value" class="text-sm text-muted" role="status">
            Loading releases…
        </p>

        <div
            v-else-if="releases.error.value"
            class="rounded-lg border border-error/40 bg-error/10 p-4 text-sm"
        >
            {{ errorMessage }}
        </div>

        <template v-else>
            <p v-if="actionError" class="text-xs text-error" role="alert">{{ actionError }}</p>
            <p v-else-if="actionNotice" class="text-xs text-muted">{{ actionNotice }}</p>
            <p class="text-sm text-muted">{{ items.length }} releases</p>
            <div
                v-if="selected.length > 0"
                class="flex flex-wrap items-center gap-3 rounded-lg border border-default bg-elevated p-3"
            >
                <p class="text-sm">{{ selected.length }} selected</p>
                <button
                    type="button"
                    class="rounded-md border border-default px-3 py-1.5 text-xs font-medium disabled:opacity-50"
                    :disabled="rematching"
                    @click="rematchSelected"
                >
                    {{ rematching ? 'Matching…' : 'Clear and match again' }}
                </button>
                <button
                    type="button"
                    class="rounded-md px-3 py-1.5 text-xs text-muted"
                    @click="selected = []"
                >
                    Clear selection
                </button>
                <p class="text-xs text-muted">
                    The stored matches are cleared; an override still wins.
                </p>
            </div>
            <p
                v-if="items.length === 0"
                class="rounded-lg border border-default bg-elevated p-4 text-sm text-muted"
            >
                No release matches these filters.
            </p>
            <ul
                v-else
                class="flex flex-col divide-y divide-default rounded-lg border border-default bg-elevated"
            >
                <li v-for="entry in items" :key="entry.id" class="flex items-center gap-3 pr-4">
                    <input
                        type="checkbox"
                        class="ml-4 size-4 shrink-0"
                        :checked="selected.includes(entry.id)"
                        :aria-label="`Select release ${entry.id}`"
                        @change="toggle(entry.id)"
                    >
                    <router-link
                        :to="`/releases/${entry.id}`"
                        class="flex min-w-0 flex-1 flex-wrap items-center justify-between gap-2 py-3 transition-colors hover:bg-default"
                    >
                        <span class="min-w-0 text-sm font-medium break-all">{{
                            entry.rel_path
                        }}</span>
                        <span
                            class="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted"
                        >
                            <span>{{ entry.state }}</span>
                            <span v-if="entry.match">{{ entry.match.kind }}</span>
                            <span v-if="entry.match?.season !== undefined">
                                season {{ entry.match.season }}
                            </span>
                            <span v-if="entry.match?.score !== undefined">
                                score {{ entry.match.score.toFixed(3) }}
                            </span>
                            <span>{{ formatInstant(entry.last_scan_at) }}</span>
                        </span>
                    </router-link>
                </li>
            </ul>
        </template>
    </div>
</template>
