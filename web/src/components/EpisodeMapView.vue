<script setup lang="ts">
    import { computed } from 'vue';
    import type { FileView } from '@/api/generated';
    import { episodeMap } from '@/model/files';
    import type { ParsedRelease } from '@/model/parsed';

    const props = defineProps<{
        files: FileView[];
        parsed: ParsedRelease;
        offset: number;
    }>();

    const rows = computed(() => episodeMap(props.files, props.parsed, props.offset));
</script>

<template>
    <section class="rounded-lg border border-default bg-elevated p-4">
        <h2 class="text-sm font-medium">Episode map</h2>
        <p class="mt-1 text-xs text-muted">
            A stored key is what the layout links. A preview applies the release offset to the
            parsed episode until the next pass stores its own key.
        </p>
        <p v-if="rows.length === 0" class="mt-3 text-sm text-muted">
            The release has no main video.
        </p>
        <div v-else class="mt-3 overflow-x-auto">
            <table class="w-full text-left text-sm">
                <thead class="text-xs text-muted">
                    <tr>
                        <th class="py-1 pr-3 font-medium">Video</th>
                        <th class="py-1 pr-3 font-medium">Parsed</th>
                        <th class="py-1 pr-3 font-medium">Offset</th>
                        <th class="py-1 font-medium">Library key</th>
                    </tr>
                </thead>
                <tbody class="divide-y divide-default">
                    <tr v-for="row in rows" :key="row.fileId">
                        <td class="py-1.5 pr-3 break-all">{{ row.path }}</td>
                        <td class="py-1.5 pr-3 font-mono text-xs">
                            <template v-if="row.parsedEpisode">
                                s{{ String(row.parsedSeason ?? 1).padStart(2, '0') }}e{{
                                    row.parsedEpisode
                                }}
                            </template>
                            <span v-else class="text-muted">none</span>
                        </td>
                        <td class="py-1.5 pr-3 font-mono text-xs">
                            {{ row.offset > 0 ? `+${row.offset}` : row.offset }}
                        </td>
                        <td class="py-1.5 font-mono text-xs">
                            {{ row.libraryKey }}
                            <span v-if="!row.stored" class="ml-1 text-muted">(preview)</span>
                        </td>
                    </tr>
                </tbody>
            </table>
        </div>
    </section>
</template>
