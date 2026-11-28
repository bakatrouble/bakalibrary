<script setup lang="ts">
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
            <button
                v-if="!confirming"
                type="button"
                class="rounded-md bg-inverted px-3 py-1.5 text-xs font-medium text-inverted disabled:opacity-50"
                :disabled="busy"
                @click="confirming = true"
            >
                {{ label }}
            </button>
            <template v-else>
                <span class="text-xs text-muted">{{ question }}</span>
                <button
                    type="button"
                    class="rounded-md bg-inverted px-3 py-1.5 text-xs font-medium text-inverted disabled:opacity-50"
                    :disabled="busy"
                    @click="run"
                >
                    {{ busy ? 'Applying…' : 'Apply now' }}
                </button>
                <button
                    type="button"
                    class="rounded-md border border-default px-3 py-1.5 text-xs font-medium disabled:opacity-50"
                    :disabled="busy"
                    @click="confirming = false"
                >
                    Cancel
                </button>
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
