<script setup lang="ts" generic="T extends object">
    import type { TableColumn } from '@nuxt/ui/components/Table.vue';
    import UTable from '@nuxt/ui/components/Table.vue';

    // Every table scrolls inside its frame, and its header stays in view while
    // the rows scroll under it. The frame clips its content to its rounded
    // border and never scrolls sideways; long text wraps instead. While
    // `barActive` is set, the bar slot replaces the header row, keeping the
    // select-all checkbox.
    defineProps<{
        data: T[];
        columns: TableColumn<T>[];
        barActive?: boolean;
        // A table can leave its rows unscrolled, so the page scrolls instead.
        scroll?: boolean;
    }>();
</script>

<template>
    <div class="overflow-hidden rounded-lg border border-default bg-elevated">
        <div
            :class="
                scroll === false
                    ? 'overflow-x-hidden'
                    : 'max-h-[70vh] overflow-x-hidden overflow-y-auto'
            "
        >
            <div
                v-if="barActive && $slots.bar"
                class="sticky top-0 z-10 flex flex-wrap items-center gap-3 bg-elevated px-4 py-3.5"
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
    </div>
</template>
