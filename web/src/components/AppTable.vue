<script setup lang="ts" generic="T extends object">
    import type { TableColumn } from '@nuxt/ui/components/Table.vue';
    import UTable from '@nuxt/ui/components/Table.vue';

    // Every table scrolls inside its frame, and its header stays in view while
    // the rows scroll under it. While `barActive` is set, the bar slot replaces
    // the header row in that same place.
    defineProps<{
        data: T[];
        columns: TableColumn<T>[];
        barActive?: boolean;
        // A table can leave its rows unscrolled, so the page scrolls instead.
        scroll?: boolean;
    }>();
</script>

<template>
    <div
        :class="[
            'rounded-lg border border-default bg-elevated',
            scroll === false ? '' : 'max-h-[70vh] overflow-auto',
        ]"
    >
        <div
            v-if="barActive && $slots.bar"
            class="sticky top-0 z-10 flex flex-wrap items-center gap-3 bg-elevated px-3 py-2"
        >
            <slot v-if="$slots['select-header']" name="select-header" />
            <slot name="bar" />
        </div>
        <u-table
            :data="data"
            :columns="columns"
            :ui="{ thead: barActive ? 'hidden' : 'sticky top-0 z-10 bg-elevated' }"
        >
            <template v-for="(_, name) in $slots" :key="name" #[name]="slotProps">
                <slot v-if="name !== 'bar'" :name="name" v-bind="slotProps" />
            </template>
        </u-table>
    </div>
</template>
