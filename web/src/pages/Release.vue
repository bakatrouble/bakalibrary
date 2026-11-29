<script setup lang="ts">
    import UAlert from '@nuxt/ui/components/Alert.vue';
    import UButton from '@nuxt/ui/components/Button.vue';
    import UCard from '@nuxt/ui/components/Card.vue';
    import UFormField from '@nuxt/ui/components/FormField.vue';
    import UInput from '@nuxt/ui/components/Input.vue';
    import USelect from '@nuxt/ui/components/Select.vue';
    import { useToast } from '@nuxt/ui/composables/useToast';
    import { useQuery, useQueryClient } from '@tanstack/vue-query';
    import { computed, ref, watch } from 'vue';
    import { rematchReleases, saveOverrides } from '@/api/actions';
    import { releaseQuery } from '@/api/queries';
    import EpisodeMapView from '@/components/EpisodeMapView.vue';
    import FileBrowser from '@/components/FileBrowser.vue';
    import PageLoader from '@/components/PageLoader.vue';
    import StateBadge from '@/components/StateBadge.vue';
    import { providerUrl } from '@/model/candidates';
    import {
        episodeKey,
        isEmptyRequest,
        type OverrideDraft,
        overrideDraft,
        overrideRequest,
        withFields,
        withFileKey,
        withSidecar,
    } from '@/model/overrides';
    import { episodeRangeText, parsedRelease } from '@/model/parsed';
    import { reportUiError } from '@/telemetry/ui-error';

    const props = defineProps<{ id: number }>();

    const client = useQueryClient();
    const toast = useToast();
    const detail = useQuery(() => releaseQuery(props.id));

    const release = computed(() => detail.data.value?.release);
    const files = computed(() => detail.data.value?.files ?? []);
    const parsed = computed(() => parsedRelease(release.value?.parsed));
    const titles = computed(() => parsed.value.titles.map((title) => title.text));
    const episodeRange = computed(() => episodeRangeText(parsed.value));

    const draft = ref<OverrideDraft>(overrideDraft(undefined));
    const keyDrafts = ref<Record<string, string>>({});
    const kindInput = ref('');
    // A select cannot take an empty value, so "automatic" stands for no kind.
    const AUTO = 'auto';
    const kindChoice = computed({
        get: () => kindInput.value || AUTO,
        set: (value: string) => {
            kindInput.value = value === AUTO ? '' : value;
        },
    });
    const kindItems = [
        { label: 'automatic', value: AUTO },
        ...['anime', 'movie', 'show'].map((value) => ({ label: value, value })),
    ];
    const seasonInput = ref('');
    const offsetInput = ref('');
    const busy = ref(false);
    const rematching = ref(false);
    const error = ref<string | undefined>();

    watch(
        detail.data,
        (value) => {
            if (value === undefined) {
                return;
            }
            const next = overrideDraft(value.overrides);
            draft.value = next;
            keyDrafts.value = {};
            kindInput.value = next.kind ?? '';
            seasonInput.value = next.season === undefined ? '' : String(next.season);
            offsetInput.value = next.offset === undefined ? '' : String(next.offset);
        },
        { immediate: true },
    );

    const mapOffset = computed(
        () => draft.value.offset ?? release.value?.match?.episode_offset ?? 0,
    );

    const errorMessage = computed(() =>
        detail.error.value instanceof Error
            ? detail.error.value.message
            : 'The release could not be loaded.',
    );

    function fail(message: string): void {
        error.value = message;
        reportUiError('release page', message);
    }

    function readInteger(value: string): number | undefined | null {
        const trimmed = value.trim();
        if (trimmed.length === 0) {
            return undefined;
        }
        return /^-?\d+$/.test(trimmed) ? Number(trimmed) : null;
    }

    async function persist(next: OverrideDraft): Promise<void> {
        const request = overrideRequest(next);
        if (isEmptyRequest(request)) {
            fail('The override would set nothing. Set a kind, season, offset or file first.');
            return;
        }
        busy.value = true;
        error.value = undefined;
        try {
            await saveOverrides(client, props.id, request);
            draft.value = next;
            toast.add({ title: 'Override saved.', color: 'success' });
        } catch (cause) {
            fail(cause instanceof Error ? cause.message : 'The override was refused.');
        } finally {
            busy.value = false;
        }
    }

    async function saveFields(): Promise<void> {
        const season = readInteger(seasonInput.value);
        const offset = readInteger(offsetInput.value);
        if (season === null || offset === null) {
            fail('Season and episode offset must be whole numbers.');
            return;
        }
        const next = withFields(draft.value, {
            kind: kindInput.value,
            season,
            offset,
        });
        await persist(next);
    }

    function setKeyDraft(path: string, value: string): void {
        keyDrafts.value = { ...keyDrafts.value, [path]: value };
    }

    function saveKey(path: string): void {
        const raw = keyDrafts.value[path] ?? draft.value.files[path] ?? '';
        const key = episodeKey(raw);
        if (key === undefined) {
            fail('An episode key looks like s01e02.');
            return;
        }
        void persist(withFileKey(draft.value, path, key));
    }

    function assign(sidecarPath: string, videoPath: string): void {
        void persist(withSidecar(draft.value, sidecarPath, videoPath));
    }

    async function rematchThis(): Promise<void> {
        rematching.value = true;
        error.value = undefined;
        try {
            const report = await rematchReleases(client, [props.id]);
            const failure = report.failures[0];
            if (failure !== undefined) {
                fail(failure.reason);
            } else {
                const state = report.releases[0]?.state;
                toast.add({
                    title:
                        state === undefined
                            ? 'Matched again.'
                            : `Matched again: the release is now ${state}.`,
                    color: 'success',
                });
            }
        } catch (cause) {
            fail(
                cause instanceof Error ? cause.message : 'The release could not be matched again.',
            );
        } finally {
            rematching.value = false;
        }
    }

    function matchUrl(): string | undefined {
        const match = release.value?.match;
        if (match === undefined) {
            return undefined;
        }
        return providerUrl(match.provider, match.provider_id, match.kind);
    }

    function reference(): string | undefined {
        const match = release.value?.match;
        if (match === undefined) {
            return undefined;
        }
        if (match.provider === 'anilist') {
            return `anilist:${match.provider_id}`;
        }
        return `${match.kind === 'show' ? 'tmdb-tv' : 'tmdb-movie'}:${match.provider_id}`;
    }
</script>

<template>
    <div class="flex flex-col gap-6">
        <div class="flex items-start justify-between gap-2">
            <div class="min-w-0 flex-1">
                <h1 class="text-2xl font-semibold tracking-tight break-all">
                    {{ release?.rel_path ?? `Release #${props.id}` }}
                </h1>
                <p v-if="release" class="mt-1 text-xs text-muted">
                    Release #{{ release.id }} · root {{ release.root_id }}
                </p>
            </div>
            <div class="shrink-0">
                <state-badge v-if="release" :state="release.state" />
            </div>
        </div>

        <page-loader v-if="detail.isPending.value" label="Loading the release…" />

        <u-alert
            color="error"
            variant="subtle"
            v-else-if="detail.error.value"
            :description="errorMessage"
        />

        <template v-else-if="release">
            <p v-if="error" class="text-xs text-error" role="alert">{{ error }}</p>

            <u-card>
                <h2 class="text-sm font-medium">Parsed release</h2>
                <ul class="mt-2 flex flex-wrap gap-x-5 gap-y-1 text-xs text-muted">
                    <li v-if="titles.length > 0">
                        <span class="text-default">Titles:</span> {{ titles.join(' · ') }}
                    </li>
                    <li v-if="parsed.season !== undefined">
                        <span class="text-default">Season hint:</span> {{ parsed.season }}
                    </li>
                    <li v-if="episodeRange">
                        <span class="text-default">Episodes:</span> {{ episodeRange }}
                    </li>
                    <li v-if="parsed.year !== undefined">
                        <span class="text-default">Year:</span> {{ parsed.year }}
                    </li>
                    <li v-if="parsed.source">
                        <span class="text-default">Source:</span> {{ parsed.source }}
                    </li>
                    <li v-if="parsed.resolution">
                        <span class="text-default">Resolution:</span> {{ parsed.resolution }}
                    </li>
                    <li v-if="reference()">
                        <span class="text-default">Match:</span>
                        <a
                            v-if="matchUrl()"
                            :href="matchUrl()"
                            target="_blank"
                            rel="noopener noreferrer"
                            class="underline-offset-2 hover:underline"
                            >{{
                                reference()
                            }}</a
                        >
                        <template v-else>{{ reference() }}</template>
                        <span v-if="release.match?.method">({{ release.match.method }})</span>
                    </li>
                    <li v-if="release.match?.score !== undefined">
                        <span class="text-default">Score:</span>
                        {{ release.match.score.toFixed(3) }}
                    </li>
                    <li v-if="release.match?.season !== undefined">
                        <span class="text-default">Season:</span> {{ release.match.season }}
                    </li>
                    <li v-if="release.match">
                        <span class="text-default">Episode offset:</span>
                        {{ release.match.episode_offset }}
                    </li>
                </ul>
            </u-card>

            <u-card>
                <h2 class="text-sm font-medium">Match</h2>
                <p class="mt-1 text-xs text-muted">
                    Clears the stored match and runs the matcher again. An override on this release
                    still wins.
                </p>
                <u-button
                    :loading="rematching"
                    color="neutral"
                    variant="outline"
                    size="sm"
                    class="mt-3"
                    type="button"
                    :disabled="rematching || busy"
                    @click="rematchThis"
                >
                    {{ rematching ? 'Matching…' : 'Clear and match again' }}
                </u-button>
            </u-card>

            <u-card>
                <h2 class="text-sm font-medium">Override fields</h2>
                <div class="mt-3 grid gap-3 sm:grid-cols-3">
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
                </div>
                <u-button
                    :loading="busy"
                    color="neutral"
                    variant="solid"
                    size="sm"
                    class="mt-3"
                    type="button"
                    :disabled="busy"
                    @click="saveFields"
                >
                    Save fields
                </u-button>
            </u-card>

            <episode-map-view :files="files" :parsed="parsed" :offset="mapOffset" />

            <file-browser
                :files="files"
                :draft="draft"
                :key-drafts="keyDrafts"
                :busy="busy"
                @key-input="setKeyDraft"
                @key-save="saveKey"
                @assign="assign"
            />
        </template>
    </div>
</template>
