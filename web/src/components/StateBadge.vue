<script setup lang="ts">
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import { computed } from 'vue';

    const props = defineProps<{ state: string }>();

    const color = computed(() => {
        switch (props.state) {
            case 'matched':
                return 'success';
            case 'review':
                return 'warning';
            case 'empty':
                return 'error';
            default:
                return 'neutral';
        }
    });
</script>

<template>
    <u-badge :color="color" variant="subtle" :label="props.state" />
</template>
