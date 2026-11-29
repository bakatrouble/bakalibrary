<script setup lang="ts">
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import UButton from '@nuxt/ui/components/Button.vue';
    import UCollapsible from '@nuxt/ui/components/Collapsible.vue';
    import UFormField from '@nuxt/ui/components/FormField.vue';
    import UInput from '@nuxt/ui/components/Input.vue';
    import USelect from '@nuxt/ui/components/Select.vue';
    import { useToast } from '@nuxt/ui/composables/useToast';
    import { useQueryClient } from '@tanstack/vue-query';
    import { ref } from 'vue';
    import {
        pinReference,
        SEARCH_PROVIDERS,
        type SearchProvider,
        searchProvider,
    } from '@/api/actions';
    import type { SearchHitView } from '@/api/generated';
    import { typeColor } from '@/model/badges';
    import { reportUiError } from '@/telemetry/ui-error';

    const props = defineProps<{
        releaseId: number;
        title: string;
        year?: number;
        season?: number;
        offset?: number;
    }>();

    const client = useQueryClient();
    const toast = useToast();
    const provider = ref<SearchProvider>('anilist');
    const providerItems = SEARCH_PROVIDERS.map((value) => ({ label: value, value }));
    const query = ref(props.title);
    const hits = ref<SearchHitView[]>([]);
    const busy = ref(false);
    const error = ref<string | undefined>();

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
        try {
            const result = await searchProvider(provider.value, title, props.year);
            hits.value = result.hits;
            if (hits.value.length === 0) {
                toast.add({
                    title: `No ${provider.value} entry matched “${title}”.`,
                    color: 'success',
                });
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
        try {
            await pinReference(client, props.releaseId, hit.reference, {
                kind: hit.kind,
                season: hit.season ?? props.season,
                offset: props.offset,
            });
            toast.add({ title: `Pinned ${hit.reference}.`, color: 'success' });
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
    <u-collapsible class="rounded-md border border-default bg-default p-3">
        <u-button color="neutral" variant="ghost" size="sm" type="button" class="font-medium">
            Search a provider by hand
        </u-button>
        <template #content>
            <form class="mt-3 flex flex-wrap items-end gap-2" @submit.prevent="run">
                <u-form-field label="Provider">
                    <u-select v-model="provider" :items="providerItems" class="w-32" />
                </u-form-field>
                <u-form-field label="Title" class="min-w-48 flex-1">
                    <u-input
                        v-model="query"
                        type="search"
                        placeholder="Release title"
                        class="w-full"
                    />
                </u-form-field>
                <u-button
                    color="neutral"
                    variant="solid"
                    size="sm"
                    type="submit"
                    :disabled="busy"
                    :loading="busy"
                >
                    Search
                </u-button>
            </form>

            <p v-if="error" class="mt-2 text-xs text-error" role="alert">{{ error }}</p>

            <ul v-if="hits.length > 0" class="mt-3 flex flex-col gap-2">
                <li
                    v-for="hit in hits"
                    :key="hit.reference"
                    class="flex flex-wrap items-start justify-between gap-2 rounded-md border border-default p-2"
                >
                    <div class="min-w-0">
                        <p class="truncate text-sm font-medium">
                            {{ hit.titles[0] ?? hit.reference }}
                        </p>
                        <p v-if="hit.titles.length > 1" class="truncate text-xs text-muted">
                            {{ hit.titles.slice(1).join(' · ') }}
                        </p>
                        <ul class="mt-1 flex flex-wrap gap-x-3 text-xs text-muted">
                            <li v-for="fact in hitFacts(hit)" :key="fact">{{ fact }}</li>
                        </ul>
                    </div>
                    <div class="flex items-center gap-2">
                        <u-badge
                            variant="subtle"
                            :color="typeColor(hit.reference.split(':')[0])"
                            :label="hit.reference"
                        />
                        <u-button
                            :loading="busy"
                            color="neutral"
                            variant="outline"
                            size="sm"
                            type="button"
                            :disabled="busy"
                            @click="pin(hit)"
                        >
                            Pin
                        </u-button>
                    </div>
                </li>
            </ul>
        </template>
    </u-collapsible>
</template>
