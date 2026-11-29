<script setup lang="ts" generic="T extends object">
    import type { TableColumn } from '@nuxt/ui/components/Table.vue';
    import UTable from '@nuxt/ui/components/Table.vue';

    // Every table scrolls inside its frame, and its header stays in view while
    // the rows scroll under it. The frame clips its content to its rounded
    // border and never scrolls sideways; cells wrap instead. While `barActive`
    // is set, the bar slot is laid over the header row, covering its labels and
    // keeping the select-all checkbox where the header has it. A table with
    // `scroll` off has no overflow box, so its header sticks to the page.
    // Vue casts an absent boolean prop to false, so the defaults are explicit.
    withDefaults(
        defineProps<{
            data: T[];
            columns: TableColumn<T>[];
            barActive?: boolean;
            scroll?: boolean;
        }>(),
        { barActive: false, scroll: true },
    );
</script>

<template>
    <div class="overflow-clip rounded-lg border border-default bg-elevated">
        <div :class="scroll === false ? '' : 'max-h-[70vh] overflow-x-hidden overflow-y-auto'">
            <div
                v-if="barActive && $slots.bar"
                class="sticky top-0 z-20 -mb-12 flex h-12 items-center gap-3 border-b border-default bg-elevated px-4"
            >
                <slot v-if="$slots['select-header']" name="select-header" />
                <slot name="bar" />
            </div>
            <u-table
                :data="data"
                :columns="columns"
                :ui="{
                    // The table's own root scrolls by default; the frame above does it instead.
                    root: 'overflow-visible',
                    thead: 'sticky top-0 z-10 bg-elevated',
                    // Cells wrap, so a long path cannot widen the table past its frame.
                    td: 'whitespace-normal',
                }"
            >
                <template v-for="(_, name) in $slots" :key="name" #[name]="slotProps">
                    <slot v-if="name !== 'bar'" :name="name" v-bind="slotProps" />
                </template>
            </u-table>
        </div>
    </div>
</template>
