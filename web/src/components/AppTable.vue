<script setup lang="ts" generic="T extends object">
    import type { TableColumn } from '@nuxt/ui/components/Table.vue';
    import UTable from '@nuxt/ui/components/Table.vue';
    import { onBeforeUnmount, onMounted, onUpdated, ref } from 'vue';

    // Every table scrolls inside its frame, and its header stays in view while
    // the rows scroll under it. The frame clips its content to its rounded
    // border and never scrolls sideways; cells wrap instead. While `barActive`
    // is set, the bar slot is laid over the header row, starting after the first
    // (select) column, so the header's own select-all checkbox stays uncovered.
    // A table with `scroll` off has no overflow box, so its header sticks to the
    // page instead. Vue casts an absent boolean prop to false, so the defaults
    // are explicit.
    withDefaults(
        defineProps<{
            data: T[];
            columns: TableColumn<T>[];
            barActive?: boolean;
            scroll?: boolean;
        }>(),
        { barActive: false, scroll: true },
    );

    const frame = ref<HTMLElement>();
    /** The width of the first header cell, which the bar starts after. */
    const selectWidth = ref(0);
    /** The header row's height, which the bar matches. */
    const headerHeight = ref(0);
    let observer: ResizeObserver | undefined;

    function measure(): void {
        const first = frame.value?.querySelector('thead th');
        selectWidth.value = first ? Math.round(first.getBoundingClientRect().width) : 0;
        const row = frame.value?.querySelector('thead tr');
        headerHeight.value = row ? Math.round(row.getBoundingClientRect().height) : 0;
    }

    onMounted(() => {
        measure();
        if (frame.value !== undefined) {
            observer = new ResizeObserver(measure);
            observer.observe(frame.value);
        }
    });
    onUpdated(measure);
    onBeforeUnmount(() => observer?.disconnect());
</script>

<template>
    <div ref="frame" :class="['overflow-clip rounded-lg border border-default bg-elevated']">
        <div :class="scroll === false ? '' : 'max-h-[70vh] overflow-x-hidden overflow-y-auto'">
            <div
                v-if="barActive && $slots.bar"
                class="sticky top-0 z-20 flex items-center gap-3 border-b border-default bg-elevated pr-4"
                :style="{
                    marginLeft: `${selectWidth}px`,
                    marginBottom: `${-headerHeight}px`,
                    height: `${headerHeight}px`,
                    paddingLeft: '1rem',
                }"
            >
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
