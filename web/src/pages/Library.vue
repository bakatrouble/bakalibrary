<script setup lang="ts">
    import { useQuery } from '@tanstack/vue-query';
    import { computed } from 'vue';
    import { libraryQuery } from '@/api/queries';
    import ApplyPanel from '@/components/ApplyPanel.vue';
    import LibraryNode from '@/components/LibraryNode.vue';
    import { buildLibraryTree, libraryTotals, nodeSummary, releasePaths } from '@/model/library';

    const query = useQuery(libraryQuery);

    const tree = computed(() => buildLibraryTree(query.data.value?.entries ?? []));
    const names = computed(() => releasePaths(query.data.value?.releases ?? []));
    const totals = computed(() => libraryTotals(tree.value));
    const counters = computed(() => [
        { label: 'Library folders', value: String(tree.value.length) },
        { label: 'Linked files', value: String(totals.value.episodes) },
        { label: 'NFO files', value: String(totals.value.nfo) },
        { label: 'Images', value: String(totals.value.images) },
    ]);

    const errorMessage = computed(() =>
        query.error.value instanceof Error
            ? query.error.value.message
            : 'The library could not be loaded.',
    );
</script>

<template>
    <div class="flex flex-col gap-6">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight">Library</h1>
            <p class="mt-1 text-sm text-muted">
                The manifest tree as Jellyfin sees it: the library folders, their shows, seasons and
                movies, and the release that contributes each path.
            </p>
            <p v-if="query.data.value" class="mt-1 font-mono text-xs text-muted">
                {{ query.data.value.output }}
            </p>
        </div>

        <p v-if="query.isPending.value" class="text-sm text-muted" role="status">
            Loading the library…
        </p>

        <div
            v-else-if="query.error.value"
            class="rounded-lg border border-error/40 bg-error/10 p-4 text-sm"
        >
            {{ errorMessage }}
        </div>

        <template v-else>
            <section aria-label="Library counts" class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                <div
                    v-for="counter in counters"
                    :key="counter.label"
                    class="rounded-lg border border-default bg-elevated p-4"
                >
                    <p class="text-xs tracking-wide text-muted uppercase">{{ counter.label }}</p>
                    <p class="mt-1 text-2xl font-semibold">{{ counter.value }}</p>
                </div>
            </section>

            <div class="rounded-lg border border-default bg-elevated p-4">
                <apply-panel
                    label="Refresh metadata"
                    question="This re-plans the library and rewrites the NFO and artwork from the stored matches. Jellyfin rereads them on its next scan."
                />
            </div>

            <p
                v-if="tree.length === 0"
                class="rounded-lg border border-default bg-elevated p-4 text-sm text-muted"
            >
                The manifest is empty. Apply the plan once the matcher has linked releases.
            </p>

            <section
                v-for="root in tree"
                :key="root.path"
                :aria-label="root.name"
                class="rounded-lg border border-default bg-elevated"
            >
                <h2
                    class="flex flex-wrap items-baseline justify-between gap-2 border-b border-default px-4 py-2 text-sm font-medium"
                >
                    <span class="break-all">{{ root.name }}</span>
                    <span class="text-xs font-normal text-muted">{{ nodeSummary(root) }}</span>
                </h2>
                <ul class="divide-y divide-default">
                    <library-node :node="root" :releases="names" :depth="0" />
                </ul>
            </section>
        </template>
    </div>
</template>
