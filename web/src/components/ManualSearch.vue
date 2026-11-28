<script setup lang="ts">
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import { useQueryClient } from '@tanstack/vue-query';
    import { ref } from 'vue';
    import {
        pinReference,
        SEARCH_PROVIDERS,
        type SearchProvider,
        searchProvider,
    } from '@/api/actions';
    import type { SearchHitView } from '@/api/generated';
    import { reportUiError } from '@/telemetry/ui-error';

    const props = defineProps<{
        releaseId: number;
        title: string;
        year?: number;
        season?: number;
        offset?: number;
    }>();

    const client = useQueryClient();
    const provider = ref<SearchProvider>('anilist');
    const query = ref(props.title);
    const hits = ref<SearchHitView[]>([]);
    const busy = ref(false);
    const error = ref<string | undefined>();
    const notice = ref<string | undefined>();

    function fail(message: string): void {
        error.value = message;
        reportUiError('review search', message);
    }

    async function run(): Promise<void> {
        const title = query.value.trim();
        if (title.length === 0) {
            fail('Enter a title to search for.');
            return;
        }
        busy.value = true;
        error.value = undefined;
        notice.value = undefined;
        try {
            const result = await searchProvider(provider.value, title, props.year);
            hits.value = result.hits;
            if (hits.value.length === 0) {
                notice.value = `No ${provider.value} entry matched “${title}”.`;
            }
        } catch (cause) {
            fail(cause instanceof Error ? cause.message : 'The search failed.');
        } finally {
            busy.value = false;
        }
    }

    async function pin(hit: SearchHitView): Promise<void> {
        busy.value = true;
        error.value = undefined;
        notice.value = undefined;
        try {
            await pinReference(client, props.releaseId, hit.reference, {
                kind: hit.kind,
                season: hit.season ?? props.season,
                offset: props.offset,
            });
            notice.value = `Pinned ${hit.reference}.`;
        } catch (cause) {
            fail(cause instanceof Error ? cause.message : 'The reference was refused.');
        } finally {
            busy.value = false;
        }
    }

    function hitFacts(hit: SearchHitView): string[] {
        const facts = [hit.kind, hit.format];
        if (hit.year !== undefined) {
            facts.push(String(hit.year));
        }
        if (hit.episodes !== undefined) {
            facts.push(`${hit.episodes} episodes`);
        }
        if (hit.season !== undefined) {
            facts.push(`season ${hit.season}`);
        }
        if (hit.airing) {
            facts.push('airing');
        }
        return facts;
    }
</script>

<template>
    <details class="rounded-md border border-default bg-default p-3">
        <summary class="cursor-pointer text-sm font-medium">Search a provider by hand</summary>
        <form class="mt-3 flex flex-wrap items-end gap-2" @submit.prevent="run">
            <label class="flex flex-col gap-1 text-xs text-muted">
                Provider
                <select
                    v-model="provider"
                    class="rounded-md border border-default bg-default px-2 py-1 text-sm text-default"
                >
                    <option v-for="value in SEARCH_PROVIDERS" :key="value" :value="value">
                        {{ value }}
                    </option>
                </select>
            </label>
            <label class="flex min-w-48 flex-1 flex-col gap-1 text-xs text-muted">
                Title
                <input
                    v-model="query"
                    type="search"
                    class="rounded-md border border-default bg-default px-2 py-1 text-sm text-default"
                    placeholder="Release title"
                >
            </label>
            <button
                type="submit"
                class="rounded-md bg-inverted px-3 py-1.5 text-xs font-medium text-inverted disabled:opacity-50"
                :disabled="busy"
            >
                Search
            </button>
        </form>

        <p v-if="error" class="mt-2 text-xs text-error" role="alert">{{ error }}</p>
        <p v-else-if="notice" class="mt-2 text-xs text-muted">{{ notice }}</p>

        <ul v-if="hits.length > 0" class="mt-3 flex flex-col gap-2">
            <li
                v-for="hit in hits"
                :key="hit.reference"
                class="flex flex-wrap items-start justify-between gap-2 rounded-md border border-default p-2"
            >
                <div class="min-w-0">
                    <p class="truncate text-sm font-medium">{{ hit.titles[0] ?? hit.reference }}</p>
                    <p v-if="hit.titles.length > 1" class="truncate text-xs text-muted">
                        {{ hit.titles.slice(1).join(' · ') }}
                    </p>
                    <ul class="mt-1 flex flex-wrap gap-x-3 text-xs text-muted">
                        <li v-for="fact in hitFacts(hit)" :key="fact">{{ fact }}</li>
                    </ul>
                </div>
                <div class="flex items-center gap-2">
                    <u-badge variant="subtle" color="neutral" :label="hit.reference" />
                    <button
                        type="button"
                        class="rounded-md border border-default px-2.5 py-1 text-xs font-medium disabled:opacity-50"
                        :disabled="busy"
                        @click="pin(hit)"
                    >
                        Pin
                    </button>
                </div>
            </li>
        </ul>
    </details>
</template>
