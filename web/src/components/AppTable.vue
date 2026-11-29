<script setup lang="ts" generic="T extends object">
    import type { TableColumn } from '@nuxt/ui/components/Table.vue';
    import UTable from '@nuxt/ui/components/Table.vue';

    // Every table scrolls inside its frame, and its header stays in view while
    // the rows scroll under it.
    defineProps<{
        data: T[];
        columns: TableColumn<T>[];
    }>();
</script>

<template>
    <div class="max-h-[70vh] overflow-auto rounded-lg border border-default bg-elevated">
        <u-table :data="data" :columns="columns" :ui="{ thead: 'sticky top-0 z-10 bg-elevated' }">
            <template v-for="(_, name) in $slots" :key="name" #[name]="slotProps">
                <slot :name="name" v-bind="slotProps" />
            </template>
        </u-table>
    </div>
</template>
