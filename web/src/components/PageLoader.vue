<script setup lang="ts">
    import USkeleton from '@nuxt/ui/components/Skeleton.vue';

    // The placeholder a page shows while its first data loads. The label is
    // announced to screen readers; the rows keep the layout from jumping.
    withDefaults(defineProps<{ label: string; rows?: number }>(), { rows: 4 });
</script>

<template>
    <div role="status" aria-live="polite" class="flex flex-col gap-3">
        <span class="sr-only">{{ label }}</span>
        <u-skeleton v-for="row in rows" :key="row" class="h-12 w-full" />
    </div>
</template>
