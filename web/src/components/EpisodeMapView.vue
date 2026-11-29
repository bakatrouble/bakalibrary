<script setup lang="ts">
    import UCard from '@nuxt/ui/components/Card.vue';
    import UTable from '@nuxt/ui/components/Table.vue';
    import { computed } from 'vue';
    import type { FileView } from '@/api/generated';
    import { episodeMap } from '@/model/files';
    import type { ParsedRelease } from '@/model/parsed';

    const props = defineProps<{
        files: FileView[];
        parsed: ParsedRelease;
        offset: number;
    }>();

    const tableRows = computed(() =>
        rows.value.map((row) => ({
            ...row,
            offsetText: row.offset > 0 ? `+${row.offset}` : String(row.offset),
        })),
    );
    const columns = [
        { accessorKey: 'path', header: 'Video' },
        { accessorKey: 'parsedEpisode', id: 'parsed', header: 'Parsed' },
        { accessorKey: 'offsetText', header: 'Offset' },
        { accessorKey: 'libraryKey', header: 'Library key' },
    ];
    const rows = computed(() => episodeMap(props.files, props.parsed, props.offset));
</script>

<template>
    <u-card>
        <h2 class="text-sm font-medium">Episode map</h2>
        <p class="mt-1 text-xs text-muted">
            A stored key is what the layout links. A preview applies the release offset to the
            parsed episode until the next pass stores its own key.
        </p>
        <p v-if="rows.length === 0" class="mt-3 text-sm text-muted">
            The release has no main video.
        </p>
        <u-table
            v-else
            :data="tableRows"
            :columns="columns"
            class="mt-3 rounded-md border border-default"
        >
            <template #parsed-cell="{ row }">
                <span class="font-mono text-xs">
                    <template v-if="row.original.parsedEpisode">
                        s{{ String(row.original.parsedSeason ?? 1).padStart(2, '0') }}e{{
                            row.original.parsedEpisode
                        }}
                    </template>
                    <span v-else class="text-muted">none</span>
                </span>
            </template>
            <template #libraryKey-cell="{ row }">
                <span class="font-mono text-xs">
                    {{ row.original.libraryKey }}
                    <span v-if="!row.original.stored" class="ml-1 text-muted">(preview)</span>
                </span>
            </template>
        </u-table>
    </u-card>
</template>
