<script setup lang="ts">
    import UButton from '@nuxt/ui/components/Button.vue';
    import UCollapsible from '@nuxt/ui/components/Collapsible.vue';
    import UFormField from '@nuxt/ui/components/FormField.vue';
    import UInput from '@nuxt/ui/components/Input.vue';
    import USelect from '@nuxt/ui/components/Select.vue';
    import { useToast } from '@nuxt/ui/composables/useToast';
    import { useQuery, useQueryClient } from '@tanstack/vue-query';
    import { computed, ref } from 'vue';
    import { acceptCandidate, saveOverrides } from '@/api/actions';
    import type { ReviewItemView } from '@/api/generated';
    import { releaseQuery } from '@/api/queries';
    import { scoredCandidates } from '@/model/candidates';
    import {
        ignoring,
        isEmptyRequest,
        overrideDraft,
        overrideRequest,
        withFields,
    } from '@/model/overrides';
    import { episodeRangeText, parsedRelease } from '@/model/parsed';
    import { reportUiError } from '@/telemetry/ui-error';
    import CandidateCard from './CandidateCard.vue';
    import EpisodeMapView from './EpisodeMapView.vue';
    import ManualSearch from './ManualSearch.vue';
    import StateBadge from './StateBadge.vue';

    const props = defineProps<{ item: ReviewItemView }>();

    const client = useQueryClient();
    const toast = useToast();
    const release = computed(() => props.item.release);
    // The queue carries no files; the episode list is the release's own detail.
    const detail = useQuery(() => releaseQuery(release.value.id));
    const files = computed(() => detail.data.value?.files ?? []);
    const parsed = computed(() => parsedRelease(release.value.parsed));
    const match = computed(() => props.item.suggestion ?? release.value.match);
    const candidates = computed(() => scoredCandidates(match.value?.candidates));
    const titles = computed(() => parsed.value.titles.map((title) => title.text));
    const episodeRange = computed(() => episodeRangeText(parsed.value));
    const searchTitle = computed(
        () =>
            titles.value[0] ??
            parsed.value.folder_title ??
            release.value.rel_path.split('/').at(-1) ??
            release.value.rel_path,
    );

    const existing = computed(() => overrideDraft(props.item.overrides));
    const kind = ref(existing.value.kind ?? match.value?.kind ?? '');
    // A select cannot take an empty value, so "automatic" stands for no kind.
    const AUTO = 'auto';
    const kindChoice = computed({
        get: () => kind.value || AUTO,
        set: (value: string) => {
            kind.value = value === AUTO ? '' : value;
        },
    });
    const kindItems = [
        { label: 'automatic', value: AUTO },
        ...['anime', 'movie', 'show'].map((value) => ({ label: value, value })),
    ];
    const season = existing.value.season ?? match.value?.season;
    const seasonInput = ref(season === undefined ? '' : String(season));
    const offsetInput = ref(String(existing.value.offset ?? match.value?.episode_offset ?? 0));
    const busy = ref(false);
    // The label of the action that is running, so only its button shows a spinner.
    const pending = ref<string | undefined>();
    // The episode map renders only once its section is opened.
    const mapOpen = ref(false);
    const error = ref<string | undefined>();

    const manualSeason = computed(() => readInteger(seasonInput.value) ?? parsed.value.season);
    const manualOffset = computed(
        () => readInteger(offsetInput.value) ?? match.value?.episode_offset,
    );

    function fail(message: string): void {
        error.value = message;
        reportUiError('review card', message);
    }

    /** A whole number, `undefined` for a blank field, or `null` when invalid. */
    function readInteger(value: string): number | undefined | null {
        const trimmed = value.trim();
        if (trimmed.length === 0) {
            return undefined;
        }
        return /^-?\d+$/.test(trimmed) ? Number(trimmed) : null;
    }

    function readFields(): { kind?: string; season?: number; offset?: number } | undefined {
        const season = readInteger(seasonInput.value);
        const offset = readInteger(offsetInput.value);
        if (season === null || offset === null) {
            fail('Season and episode offset must be whole numbers.');
            return undefined;
        }
        const fields: { kind?: string; season?: number; offset?: number } = {};
        if (kind.value.length > 0) {
            fields.kind = kind.value;
        }
        if (season !== undefined) {
            fields.season = season;
        }
        if (offset !== undefined) {
            fields.offset = offset;
        }
        return fields;
    }

    async function run(action: string, task: () => Promise<unknown>): Promise<void> {
        busy.value = true;
        pending.value = action;
        error.value = undefined;
        try {
            await task();
            toast.add({ title: `${action} saved.`, color: 'success' });
        } catch (cause) {
            fail(cause instanceof Error ? cause.message : `${action} failed.`);
        } finally {
            busy.value = false;
            pending.value = undefined;
        }
    }

    async function accept(index: number): Promise<void> {
        const fields = readFields();
        if (fields === undefined) {
            return;
        }
        await run('The match', () =>
            acceptCandidate(client, release.value.id, index, {
                season: fields.season,
                offset: fields.offset,
            }),
        );
    }

    async function saveFields(): Promise<void> {
        const fields = readFields();
        if (fields === undefined) {
            return;
        }
        if (
            fields.kind === undefined &&
            fields.season === undefined &&
            fields.offset === undefined
        ) {
            fail('Set a kind, season or episode offset first.');
            return;
        }
        const request = overrideRequest(withFields(existing.value, fields));
        if (isEmptyRequest(request)) {
            fail('Set a kind, season or episode offset first.');
            return;
        }
        await run('The override', () => saveOverrides(client, release.value.id, request));
    }

    async function ignore(): Promise<void> {
        const request = overrideRequest(ignoring(existing.value));
        await run('The ignore rule', () => saveOverrides(client, release.value.id, request));
    }
</script>

<template>
    <article class="rounded-lg border border-default bg-elevated p-4">
        <header class="flex items-start justify-between gap-2">
            <div class="min-w-0 flex-1">
                <h2 class="font-semibold break-all">{{ release.rel_path }}</h2>
                <p class="mt-1 text-xs text-muted">Release #{{ release.id }}</p>
            </div>
            <div class="shrink-0">
                <state-badge :state="release.state" />
            </div>
        </header>

        <div class="mt-4 flex flex-col gap-6">
            <div class="flex min-w-0 flex-col gap-4">
                <section aria-label="Parsed release">
                    <h3 class="text-sm font-medium">Parsed release</h3>
                    <ul class="mt-2 flex flex-wrap gap-x-5 gap-y-1 text-xs text-muted">
                        <li v-if="titles.length > 0">
                            <span class="text-default">Titles:</span> {{ titles.join(' · ') }}
                        </li>
                        <li v-if="parsed.season !== undefined">
                            <span class="text-default">Season:</span> {{ parsed.season }}
                        </li>
                        <li v-if="episodeRange">
                            <span class="text-default">Episodes:</span> {{ episodeRange }}
                        </li>
                        <li v-if="parsed.year !== undefined">
                            <span class="text-default">Year:</span> {{ parsed.year }}
                        </li>
                        <li v-if="parsed.kind">
                            <span class="text-default">Kind:</span> {{ parsed.kind }}
                        </li>
                        <li v-if="parsed.resolution">
                            <span class="text-default">Resolution:</span> {{ parsed.resolution }}
                        </li>
                    </ul>
                </section>

                <u-collapsible
                    class="rounded-md border border-default bg-default p-3"
                    @update:open="mapOpen = $event"
                >
                    <u-button
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        type="button"
                        class="font-medium"
                    >
                        Episode map
                    </u-button>
                    <template #content>
                        <episode-map-view
                            v-if="mapOpen"
                            class="mt-3"
                            :files="files"
                            :parsed="parsed"
                            :offset="manualOffset ?? 0"
                        />
                    </template>
                </u-collapsible>
            </div>

            <div class="flex min-w-0 flex-col gap-4">
                <section aria-label="Candidates">
                    <h3 class="text-sm font-medium">
                        Candidates
                        <span v-if="candidates.length > 0" class="text-muted"
                            >({{ candidates.length }})</span
                        >
                    </h3>
                    <p v-if="candidates.length === 0" class="mt-2 text-sm text-muted">
                        The matcher found no candidate. Search a provider by hand below.
                    </p>
                    <ul v-else class="mt-2 flex flex-col gap-2">
                        <li
                            v-for="(scored, index) in candidates"
                            :key="scored.candidate.provider_id"
                        >
                            <candidate-card
                                :scored="scored"
                                :index="index"
                                :busy="pending === 'The match'"
                                @accept="accept"
                            />
                        </li>
                    </ul>
                </section>

                <section aria-label="Release fields" class="grid gap-3 sm:grid-cols-3">
                    <u-form-field label="Kind">
                        <u-select v-model="kindChoice" :items="kindItems" class="w-full" />
                    </u-form-field>
                    <u-form-field label="Season">
                        <u-input
                            v-model="seasonInput"
                            type="number"
                            inputmode="numeric"
                            class="w-full"
                        />
                    </u-form-field>
                    <u-form-field label="Episode offset">
                        <u-input
                            v-model="offsetInput"
                            type="number"
                            inputmode="numeric"
                            class="w-full"
                        />
                    </u-form-field>
                </section>

                <div class="flex flex-wrap gap-2">
                    <u-button
                        :loading="pending === 'The override'"
                        color="neutral"
                        variant="outline"
                        size="sm"
                        type="button"
                        :disabled="busy"
                        @click="saveFields"
                    >
                        Save kind, season and offset
                    </u-button>
                    <u-button
                        :loading="pending === 'The ignore rule'"
                        color="error"
                        variant="outline"
                        size="sm"
                        type="button"
                        :disabled="busy"
                        @click="ignore"
                    >
                        Ignore release
                    </u-button>
                </div>

                <p v-if="error" class="text-xs text-error" role="alert">{{ error }}</p>

                <manual-search
                    :release-id="release.id"
                    :title="searchTitle"
                    :year="parsed.year"
                    :season="manualSeason"
                    :offset="manualOffset"
                />
            </div>
        </div>
    </article>
</template>
