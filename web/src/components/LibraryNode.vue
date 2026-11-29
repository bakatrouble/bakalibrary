<script setup lang="ts">
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import UButton from '@nuxt/ui/components/Button.vue';
    import ULink from '@nuxt/ui/components/Link.vue';
    import { computed, ref } from 'vue';
    import { type LibraryNode, nodeSummary } from '@/model/library';

    const props = withDefaults(
        defineProps<{
            node: LibraryNode;
            releases: Map<number, string>;
            depth?: number;
        }>(),
        { depth: 0 },
    );

    // The first two levels open on their own: the library folders and the
    // items below them, so a show's seasons are one click away.
    const open = ref(props.depth < 1);

    const releasePath = computed(() =>
        props.node.releaseId === undefined ? undefined : props.releases.get(props.node.releaseId),
    );
</script>

<template>
    <li>
        <div
            class="flex min-w-0 items-center gap-x-2 px-3 py-1.5 text-sm whitespace-nowrap hover:bg-default"
            :style="{ paddingLeft: `${0.75 + depth * 1.25}rem` }"
        >
            <template v-if="node.folder">
                <u-button
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    class="flex min-w-0 flex-1 items-center gap-1.5"
                    type="button"
                    :aria-expanded="open"
                    :aria-label="`${open ? 'Collapse' : 'Expand'} ${node.name}`"
                    @click="open = !open"
                >
                    <span aria-hidden="true" class="w-3 text-xs text-muted">{{
                        open ? '▾' : '▸'
                    }}</span>
                    <span class="min-w-0 truncate font-medium" :title="node.name">{{
                        node.name
                    }}</span>
                </u-button>
                <span class="shrink-0 text-xs text-muted">{{ nodeSummary(node) }}</span>
                <span class="shrink-0"
                    ><u-badge color="neutral" variant="subtle" :label="node.kind ?? 'dir'" /></span
                >
            </template>
            <template v-else>
                <span class="w-3" aria-hidden="true" />
                <span class="min-w-0 truncate" :title="node.name">{{ node.name }}</span>
                <span v-if="node.kind !== undefined" class="shrink-0">
                    <u-badge color="neutral" variant="subtle" :label="node.kind" />
                </span>
                <span
                    v-if="node.target !== undefined"
                    class="truncate text-xs text-muted"
                    :title="node.target"
                >
                    → {{ node.target }}
                </span>
            </template>
            <u-link
                v-if="node.releaseId !== undefined"
                :to="`/releases/${node.releaseId}`"
                class="ml-auto shrink-0 text-xs text-muted transition-colors hover:text-highlighted"
                :title="releasePath"
            >
                release #{{ node.releaseId }}
            </u-link>
        </div>
        <ul v-if="node.folder && open && node.children.length > 0">
            <library-node
                v-for="child in node.children"
                :key="child.path"
                :node="child"
                :releases="releases"
                :depth="depth + 1"
            />
        </ul>
    </li>
</template>
