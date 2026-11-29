<script setup lang="ts">
    import UAlert from '@nuxt/ui/components/Alert.vue';
    import UButton from '@nuxt/ui/components/Button.vue';
    import ULink from '@nuxt/ui/components/Link.vue';
    import { useQuery, useQueryClient } from '@tanstack/vue-query';
    import { computed, ref, watch } from 'vue';
    import { useRoute } from 'vue-router';
    import { rematchReleases } from '@/api/actions';
    import { type ReleaseFilters, releaseListOptions, sourcesQuery } from '@/api/queries';
    import { matchedTitle } from '@/model/candidates';
    import { reportUiError } from '@/telemetry/ui-error';

    const STATES = ['pending', 'matched', 'review', 'ignored', 'empty'] as const;
    const KINDS = ['anime', 'movie', 'show'] as const;

    const route = useRoute();
    // The text search runs on every keystroke over the loaded rows, so it needs
    // no submit; the state, kind and root filters still go to the server.
    const search = ref('');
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
    const loaded = computed(() => releases.data.value ?? []);
    const errorMessage = computed(() =>
        releases.error.value instanceof Error
            ? releases.error.value.message
            : 'The releases could not be loaded.',
    );

    /** Each row with its matched title, read once per load. */
    const rows = computed(() =>
        loaded.value.map((entry) => ({
            entry,
            title: matchedTitle(entry.match) ?? '',
        })),
    );

    /** The rows whose path or matched title contains the search text. */
    const items = computed(() => {
        const needle = search.value.trim().toLowerCase();
        if (needle.length === 0) {
            return rows.value;
        }
        return rows.value.filter(
            ({ entry, title }) =>
                entry.rel_path.toLowerCase().includes(needle) ||
                title.toLowerCase().includes(needle),
        );
    });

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

    const allVisibleSelected = computed(
        () =>
            items.value.length > 0 &&
            items.value.every(({ entry }) => selected.value.includes(entry.id)),
    );

    function toggleVisible(): void {
        if (allVisibleSelected.value) {
            const visible = new Set(items.value.map(({ entry }) => entry.id));
            selected.value = selected.value.filter((id) => !visible.has(id));
        } else {
            const current = new Set(selected.value);
            for (const { entry } of items.value) {
                current.add(entry.id);
            }
            selected.value = [...current];
        }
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

    function reset(): void {
        search.value = '';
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
                Every folder the watcher found, with the title it matched. Open one to see its
                files, episode map and sidecar links, and to re-key a file or move a sidecar.
            </p>
        </div>

        <form
            class="grid gap-3 rounded-lg border border-default bg-elevated p-4 sm:grid-cols-2 lg:grid-cols-5"
            @submit.prevent
        >
            <label class="flex flex-col gap-1 text-xs text-muted lg:col-span-2">
                Search release or matched title
                <input
                    v-model="search"
                    type="search"
                    class="rounded-md border border-default bg-default px-2 py-1 text-sm text-default"
                    placeholder="Release path or title"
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
                <u-button color="neutral" variant="outline" size="sm" type="button" @click="reset">
                    Reset
                </u-button>
                <p class="self-center text-xs text-muted">
                    A kind filter reads the match, so unmatched releases drop out.
                </p>
            </div>
        </form>

        <p v-if="releases.isPending.value" class="text-sm text-muted" role="status">
            Loading releases…
        </p>

        <u-alert
            color="error"
            variant="subtle"
            v-else-if="releases.error.value"
            :description="errorMessage"
        />

        <template v-else>
            <p v-if="actionError" class="text-xs text-error" role="alert">{{ actionError }}</p>
            <p v-else-if="actionNotice" class="text-xs text-muted">{{ actionNotice }}</p>
            <p class="text-sm text-muted">{{ items.length }} of {{ loaded.length }} releases</p>
            <div
                v-if="selected.length > 0"
                class="flex flex-wrap items-center gap-3 rounded-lg border border-default bg-elevated p-3"
            >
                <p class="text-sm">{{ selected.length }} selected</p>
                <u-button
                    color="neutral"
                    variant="outline"
                    size="sm"
                    type="button"
                    :disabled="rematching"
                    @click="rematchSelected"
                >
                    {{ rematching ? 'Matching…' : 'Clear and match again' }}
                </u-button>
                <u-button
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    type="button"
                    @click="selected = []"
                >
                    Clear selection
                </u-button>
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
            <div v-else class="overflow-x-auto rounded-lg border border-default bg-elevated">
                <table class="w-full min-w-3xl text-left text-sm">
                    <thead class="border-b border-default text-xs text-muted">
                        <tr>
                            <th class="w-10 px-3 py-2">
                                <input
                                    type="checkbox"
                                    class="size-4"
                                    :checked="allVisibleSelected"
                                    aria-label="Select every shown release"
                                    @change="toggleVisible"
                                >
                            </th>
                            <th class="px-3 py-2 font-medium">Release</th>
                            <th class="px-3 py-2 font-medium">Matched title</th>
                            <th class="px-3 py-2 font-medium">State</th>
                            <th class="px-3 py-2 font-medium">Kind</th>
                            <th class="px-3 py-2 font-medium">Season</th>
                            <th class="px-3 py-2 font-medium">Score</th>
                            <th class="px-3 py-2 font-medium">Scanned</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-default">
                        <tr
                            v-for="{ entry, title } in items"
                            :key="entry.id"
                            class="hover:bg-default"
                        >
                            <td class="px-3 py-2">
                                <input
                                    type="checkbox"
                                    class="size-4"
                                    :checked="selected.includes(entry.id)"
                                    :aria-label="`Select release ${entry.id}`"
                                    @change="toggle(entry.id)"
                                >
                            </td>
                            <td class="px-3 py-2">
                                <u-link
                                    :to="`/releases/${entry.id}`"
                                    class="font-medium break-all underline-offset-2 hover:underline"
                                >
                                    {{ entry.rel_path }}
                                </u-link>
                            </td>
                            <td class="px-3 py-2">
                                <span v-if="title">{{ title }}</span>
                                <span v-else class="text-muted">—</span>
                            </td>
                            <td class="px-3 py-2 text-muted">{{ entry.state }}</td>
                            <td class="px-3 py-2 text-muted">{{ entry.match?.kind ?? '—' }}</td>
                            <td class="px-3 py-2 text-muted tabular-nums">
                                {{ entry.match?.season ?? '—' }}
                            </td>
                            <td class="px-3 py-2 font-mono text-muted tabular-nums">
                                {{
                                    entry.match?.score !== undefined
                                        ? entry.match.score.toFixed(3)
                                        : '—'
                                }}
                            </td>
                            <td class="px-3 py-2 whitespace-nowrap text-muted">
                                {{ formatInstant(entry.last_scan_at) }}
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </template>
    </div>
</template>
