<script setup lang="ts">
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import UButton from '@nuxt/ui/components/Button.vue';
    import UCheckbox from '@nuxt/ui/components/Checkbox.vue';
    import type { CleanupRowView } from '@/api/generated';
    import { typeColor } from '@/model/badges';
    import { reasonLabel, roleSummary } from '@/model/cleanup';
    import { formatBytes } from '@/model/plan';
    import { formatInstant } from '@/utils/instant';

    const props = defineProps<{
        row: CleanupRowView;
        selected: boolean;
        expanded: boolean;
    }>();

    const emit = defineEmits<{
        select: [];
        files: [];
    }>();
</script>

<template>
    <li class="px-4 py-2">
        <div class="flex flex-wrap items-start gap-x-3 gap-y-1 text-sm">
            <u-checkbox
                class="mt-1"
                :aria-label="`Select ${props.row.rel_path}`"
                :model-value="props.selected"
                :disabled="!props.row.selectable"
                @update:model-value="emit('select')"
            />
            <div class="min-w-0 flex-1">
                <p class="font-medium break-all">{{ props.row.rel_path }}</p>
                <p class="text-xs break-all text-muted">
                    {{ props.row.root }} · {{ formatBytes(props.row.size) }} ·
                    {{ props.row.file_count }} file{{ props.row.file_count === 1 ? '' : 's' }}
                    <template v-if="roleSummary(props.row.roles)">
                        · {{ roleSummary(props.row.roles) }}
                    </template>
                </p>
                <p class="mt-0.5 text-xs text-muted">
                    last changed {{ formatInstant(props.row.last_changed) }} · fingerprint
                    <span class="font-mono">{{ props.row.fingerprint }}</span>
                </p>
            </div>
            <u-badge
                :color="typeColor(props.row.reason)"
                variant="subtle"
                :label="reasonLabel(props.row.reason)"
            />
            <u-badge :color="typeColor(props.row.kind)" variant="outline" :label="props.row.kind" />
            <u-button
                color="neutral"
                variant="ghost"
                size="sm"
                v-if="props.row.files.length > 0"
                type="button"
                class="text-xs text-muted transition-colors hover:text-highlighted"
                :aria-expanded="props.expanded"
                @click="emit('files')"
            >
                {{ props.expanded ? 'Hide files' : 'Show files' }}
            </u-button>
        </div>
        <ul v-if="props.expanded" class="mt-2 ml-6 flex flex-col gap-0.5 text-xs text-muted">
            <li
                v-for="file in props.row.files"
                :key="file.rel_path"
                class="flex flex-wrap justify-between gap-2"
            >
                <span class="break-all">{{ file.rel_path }}</span>
                <span class="whitespace-nowrap"
                    >{{ file.role }} · {{ formatBytes(file.size) }}</span
                >
            </li>
        </ul>
    </li>
</template>
