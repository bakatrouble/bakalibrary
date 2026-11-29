<script setup lang="ts">
    import UButton from '@nuxt/ui/components/Button.vue';
    import { useQueryClient } from '@tanstack/vue-query';
    import { computed, ref } from 'vue';
    import { applyPlan } from '@/api/actions';
    import type { ApplyResponse } from '@/api/generated';
    import { reportUiError } from '@/telemetry/ui-error';

    const props = defineProps<{
        label?: string;
        question?: string;
    }>();

    const client = useQueryClient();
    const confirming = ref(false);
    const busy = ref(false);
    const error = ref<string | undefined>();
    const result = ref<ApplyResponse | undefined>();

    const label = computed(() => props.label ?? 'Apply the plan');
    const question = computed(
        () =>
            props.question ??
            'This links and removes files under the output root. Nothing is rescanned.',
    );

    async function run(): Promise<void> {
        busy.value = true;
        error.value = undefined;
        try {
            result.value = await applyPlan(client);
            confirming.value = false;
        } catch (cause) {
            const message = cause instanceof Error ? cause.message : 'The apply failed.';
            error.value = message;
            reportUiError('apply', message);
        } finally {
            busy.value = false;
        }
    }
</script>

<template>
    <div class="flex flex-col gap-2">
        <div class="flex flex-wrap items-center gap-2">
            <u-button
                color="neutral"
                variant="solid"
                size="sm"
                v-if="!confirming"
                type="button"
                :disabled="busy"
                @click="confirming = true"
            >
                {{ label }}
            </u-button>
            <template v-else>
                <span class="text-xs text-muted">{{ question }}</span>
                <u-button
                    :loading="busy"
                    color="neutral"
                    variant="solid"
                    size="sm"
                    type="button"
                    :disabled="busy"
                    @click="run"
                >
                    {{ busy ? 'Applying…' : 'Apply now' }}
                </u-button>
                <u-button
                    color="neutral"
                    variant="outline"
                    size="sm"
                    type="button"
                    :disabled="busy"
                    @click="confirming = false"
                >
                    Cancel
                </u-button>
            </template>
        </div>

        <p v-if="error" class="text-xs text-error" role="alert">{{ error }}</p>
        <p v-else-if="result" class="text-xs text-muted" role="status">
            Wrote {{ result.sync.written }}, removed {{ result.sync.removed }}, left
            {{ result.sync.conflicts }} conflict(s) alone over {{ result.sync.planned }}
            release(s).
        </p>
    </div>
</template>
