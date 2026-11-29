<script setup lang="ts">
    import UAlert from '@nuxt/ui/components/Alert.vue';
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import UButton from '@nuxt/ui/components/Button.vue';
    import UCheckbox from '@nuxt/ui/components/Checkbox.vue';
    import UEmpty from '@nuxt/ui/components/Empty.vue';
    import UFormField from '@nuxt/ui/components/FormField.vue';
    import UInput from '@nuxt/ui/components/Input.vue';
    import ULink from '@nuxt/ui/components/Link.vue';
    import USelect from '@nuxt/ui/components/Select.vue';
    import { useToast } from '@nuxt/ui/composables/useToast';
    import { useQuery, useQueryClient } from '@tanstack/vue-query';
    import { computed, ref, watch } from 'vue';
    import { useRoute } from 'vue-router';
    import { rematchReleases } from '@/api/actions';
    import { type ReleaseFilters, releaseListOptions, sourcesQuery } from '@/api/queries';
    import AppTable from '@/components/AppTable.vue';
    import PageLoader from '@/components/PageLoader.vue';
    import StateBadge from '@/components/StateBadge.vue';
    import { typeColor } from '@/model/badges';
    import { matchedTitle } from '@/model/candidates';
    import { reportUiError } from '@/telemetry/ui-error';

    const STATES = ['pending', 'matched', 'review', 'ignored', 'empty'] as const;
    const KINDS = ['anime', 'movie', 'show'] as const;
    // A select cannot take an empty value, so "any" stands for no filter.
    const ANY = 'any';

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

    /** The table's rows: the release fields as flat columns, plus the entry. */
    const tableRows = computed(() =>
        items.value.map(({ entry, title }) => ({
            id: entry.id,
            rel_path: entry.rel_path,
            title: title.length > 0 ? title : '—',
            state: entry.state,
            kind: entry.match?.kind ?? '—',
            season: entry.match?.season ?? '—',
            score: entry.match?.score !== undefined ? entry.match.score.toFixed(3) : '—',
            scanned: formatInstant(entry.last_scan_at),
        })),
    );

    const columns = [
        { id: 'select', header: '' },
        { accessorKey: 'rel_path', header: 'Release / matched title' },
        { accessorKey: 'state', header: 'State' },
        { accessorKey: 'kind', header: 'Kind' },
        { accessorKey: 'season', header: 'Season' },
        { accessorKey: 'score', header: 'Score' },
        { accessorKey: 'scanned', header: 'Scanned' },
    ];

    const client = useQueryClient();
    const toast = useToast();
    const selected = ref<number[]>([]);
    const rematching = ref(false);
    const actionError = ref<string | undefined>();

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
        try {
            const report = await rematchReleases(client, ids);
            const failures = report.failures.length;
            toast.add({
                title:
                    failures === 0
                        ? `Matched ${report.releases.length} ${report.releases.length === 1 ? 'release' : 'releases'} again.`
                        : `Matched ${report.releases.length} again; ${failures} failed: ${report.failures[0]?.reason ?? ''}`,
                color: 'success',
            });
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

    /** A filter as a select value: `''` (no filter) shows as "any". */
    function choice(filter: { value: string }) {
        return computed({
            get: () => filter.value || ANY,
            set: (value: string) => {
                filter.value = value === ANY ? '' : value;
            },
        });
    }
    const stateChoice = choice(state);
    const kindChoice = choice(kind);
    const rootChoice = choice(root);

    const stateItems = [
        { label: 'any state', value: ANY },
        ...STATES.map((value) => ({ label: value, value })),
    ];
    const kindItems = [
        { label: 'any kind', value: ANY },
        ...KINDS.map((value) => ({ label: value, value })),
    ];
    const rootItems = computed(() => [
        { label: 'any root', value: ANY },
        ...(sources.data.value ?? []).map((entry) => ({
            label: rootLabel(entry.path),
            value: String(entry.id),
        })),
    ]);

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
            <u-form-field label="Search release or matched title" class="lg:col-span-2">
                <u-input
                    v-model="search"
                    type="search"
                    placeholder="Release path or title"
                    class="w-full"
                />
            </u-form-field>
            <u-form-field label="State">
                <u-select v-model="stateChoice" :items="stateItems" class="w-full" />
            </u-form-field>
            <u-form-field label="Kind">
                <u-select v-model="kindChoice" :items="kindItems" class="w-full" />
            </u-form-field>
            <u-form-field label="Source root">
                <u-select v-model="rootChoice" :items="rootItems" class="w-full" />
            </u-form-field>
            <div class="flex gap-2 sm:col-span-2 lg:col-span-5">
                <u-button color="neutral" variant="outline" size="sm" type="button" @click="reset">
                    Reset
                </u-button>
                <p class="self-center text-xs text-muted">
                    A kind filter reads the match, so unmatched releases drop out.
                </p>
            </div>
        </form>

        <page-loader v-if="releases.isPending.value" label="Loading releases…" />

        <u-alert
            v-else-if="releases.error.value"
            color="error"
            variant="subtle"
            :description="errorMessage"
        />

        <template v-else>
            <u-alert v-if="actionError" color="error" variant="subtle" :description="actionError" />
            <p class="text-sm text-muted">{{ items.length }} of {{ loaded.length }} releases</p>
            <u-empty v-if="items.length === 0" description="No release matches these filters." />
            <app-table
                :data="tableRows"
                :columns="columns"
                :bar-active="selected.length > 0"
                :scroll="false"
            >
                <template #bar>
                    <p class="text-sm">{{ selected.length }} selected</p>
                    <p class="text-xs text-muted">
                        The stored matches are cleared; an override still wins.
                    </p>
                    <div class="ml-auto flex items-center gap-2">
                        <u-button
                            color="neutral"
                            variant="outline"
                            size="sm"
                            type="button"
                            :disabled="rematching"
                            :loading="rematching"
                            @click="rematchSelected"
                        >
                            {{ rematching ? 'Matching…' : 'Clear and match again' }}
                        </u-button>
                        <u-button
                            color="neutral"
                            variant="outline"
                            size="sm"
                            type="button"
                            @click="selected = []"
                        >
                            Clear selection
                        </u-button>
                    </div>
                </template>
                <template #select-header>
                    <u-checkbox
                        :model-value="allVisibleSelected"
                        aria-label="Select every shown release"
                        @update:model-value="toggleVisible"
                    />
                </template>
                <template #select-cell="{ row }">
                    <u-checkbox
                        :model-value="selected.includes(row.original.id)"
                        :aria-label="`Select release ${row.original.id}`"
                        @update:model-value="toggle(row.original.id)"
                    />
                </template>
                <template #rel_path-cell="{ row }">
                    <u-link
                        :to="`/releases/${row.original.id}`"
                        class="font-medium break-all underline-offset-2 hover:underline"
                    >
                        {{ row.original.rel_path }}
                    </u-link>
                    <p class="text-xs break-all text-muted">{{ row.original.title }}</p>
                </template>
                <template #state-cell="{ row }">
                    <state-badge :state="row.original.state" />
                </template>
                <template #kind-cell="{ row }">
                    <u-badge
                        v-if="row.original.kind !== '—'"
                        :color="typeColor(row.original.kind)"
                        variant="subtle"
                        :label="row.original.kind"
                    />
                    <span v-else class="text-muted">—</span>
                </template>
                <template #scanned-cell="{ row }">
                    <span class="whitespace-nowrap text-muted">{{ row.original.scanned }}</span>
                </template>
            </app-table>
        </template>
    </div>
</template>
