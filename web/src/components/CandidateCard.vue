<script setup lang="ts">
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import UButton from '@nuxt/ui/components/Button.vue';
    import { computed } from 'vue';
    import { typeColor } from '@/model/badges';
    import {
        candidateFacts,
        candidateSynonyms,
        candidateTitle,
        providerUrl,
        type ScoredCandidate,
        scoreBreakdown,
        scoreText,
    } from '@/model/candidates';

    const props = defineProps<{
        scored: ScoredCandidate;
        index: number;
        busy: boolean;
    }>();

    const emit = defineEmits<{ accept: [index: number] }>();

    const title = computed(() => candidateTitle(props.scored.candidate));
    const synonyms = computed(() => candidateSynonyms(props.scored.candidate));
    const facts = computed(() => candidateFacts(props.scored.candidate));
    const parts = computed(() => scoreBreakdown(props.scored));
    const provider = computed(() => props.scored.candidate.provider);
    const link = computed(() =>
        providerUrl(
            props.scored.candidate.provider,
            props.scored.candidate.provider_id,
            props.scored.candidate.kind,
        ),
    );
</script>

<template>
    <article class="flex flex-col gap-3 rounded-md border border-default bg-default p-3">
        <header class="min-w-0">
            <p class="truncate font-medium" :title="title">{{ title }}</p>
        </header>

        <div class="grid gap-3 text-xs sm:grid-cols-2">
            <div class="flex min-w-0 flex-col gap-2">
                <ul v-if="synonyms.length > 0" class="flex flex-col gap-0.5 text-muted">
                    <li
                        v-for="synonym in synonyms"
                        :key="synonym"
                        class="truncate"
                        :title="synonym"
                    >
                        {{ synonym }}
                    </li>
                </ul>
                <ul class="flex flex-col gap-0.5 text-muted">
                    <li v-for="fact in facts" :key="fact">{{ fact }}</li>
                </ul>
            </div>

            <dl class="grid grid-cols-2 content-start gap-x-4 gap-y-1 self-start">
                <div
                    v-for="part in parts"
                    :key="part.label"
                    class="flex items-baseline justify-between gap-2"
                    :class="part.label === 'Total' ? 'font-semibold text-default' : 'text-muted'"
                >
                    <dt>{{ part.label }}</dt>
                    <dd class="font-mono tabular-nums">{{ scoreText(part.value) }}</dd>
                </div>
            </dl>
        </div>

        <footer class="flex flex-wrap items-center justify-between gap-2">
            <a
                v-if="link"
                :href="link"
                target="_blank"
                rel="noopener noreferrer"
                class="underline-offset-2 hover:underline"
            >
                <u-badge variant="subtle" :color="typeColor(provider)" :label="provider" />
                <span class="sr-only">Open {{ provider }} page</span>
            </a>
            <u-badge v-else variant="subtle" :color="typeColor(provider)" :label="provider" />
            <u-button
                :loading="props.busy"
                color="neutral"
                variant="solid"
                size="sm"
                type="button"
                :disabled="props.busy"
                @click="emit('accept', props.index)"
            >
                Accept
            </u-button>
        </footer>
    </article>
</template>
