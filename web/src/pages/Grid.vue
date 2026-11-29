<script setup lang="ts">
    import UAlert from '@nuxt/ui/components/Alert.vue';
    import { useQuery } from '@tanstack/vue-query';
    import { computed } from 'vue';
    import { RouterLink } from 'vue-router';
    import { libraryQuery } from '@/api/queries';
    import { buildLibraryTree, coverLibraries, coverUrl } from '@/model/library';

    const query = useQuery(libraryQuery);
    const libraries = computed(() =>
        coverLibraries(buildLibraryTree(query.data.value?.entries ?? [])),
    );
    const errorMessage = computed(() =>
        query.error.value instanceof Error
            ? query.error.value.message
            : 'The library could not be loaded.',
    );

    function initial(name: string): string {
        return name.trim().charAt(0).toUpperCase() || '?';
    }
</script>

<template>
    <div class="flex flex-col gap-8">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight">Grid</h1>
            <p class="mt-1 text-sm text-muted">
                The library by title: each library folder with its shows and movies, and the poster
                that Jellyfin shows for each.
            </p>
        </div>

        <p v-if="query.isPending.value" class="text-sm text-muted" role="status">
            Loading the library…
        </p>

        <u-alert
            color="error"
            variant="subtle"
            v-else-if="query.error.value"
            :description="errorMessage"
        />

        <p
            v-else-if="libraries.length === 0"
            class="rounded-lg border border-default bg-elevated p-4 text-sm text-muted"
        >
            The library is empty.
        </p>

        <template v-else>
            <section v-for="library in libraries" :key="library.path" class="flex flex-col gap-3">
                <h2 class="flex items-baseline gap-2 text-lg font-semibold">
                    {{ library.name }}
                    <span class="text-xs font-normal text-muted">{{ library.titles.length }}</span>
                </h2>
                <p
                    v-if="library.titles.length === 0"
                    class="rounded-lg border border-default bg-elevated p-4 text-sm text-muted"
                >
                    No titles in this library yet.
                </p>
                <ul v-else class="grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-4">
                    <li
                        v-for="title in library.titles"
                        :key="title.path"
                        class="flex min-w-0 flex-col gap-2"
                    >
                        <component
                            :is="title.releaseId === undefined ? 'div' : RouterLink"
                            :to="
                                title.releaseId === undefined
                                    ? undefined
                                    : `/releases/${title.releaseId}`
                            "
                            :title="
                                title.releaseId === undefined
                                    ? undefined
                                    : `Open the release for ${title.name}`
                            "
                            class="flex min-w-0 flex-col gap-2 rounded-md outline-none focus-visible:ring-2 focus-visible:ring-primary"
                        >
                            <div
                                class="relative aspect-2/3 overflow-hidden rounded-md border border-default bg-elevated"
                            >
                                <img
                                    v-if="title.cover"
                                    :src="coverUrl(title.cover)"
                                    :alt="title.name"
                                    loading="lazy"
                                    class="size-full object-cover"
                                >
                                <div
                                    v-else
                                    class="flex size-full items-center justify-center text-3xl font-semibold text-muted"
                                    role="img"
                                    :aria-label="`${title.name}, no poster`"
                                >
                                    {{ initial(title.name) }}
                                </div>
                            </div>
                            <div class="min-w-0">
                                <p class="truncate text-sm font-medium" :title="title.name">
                                    {{ title.name }}
                                </p>
                                <p v-if="title.episodes > 0" class="text-xs text-muted">
                                    {{ title.episodes }}
                                    {{ title.episodes === 1 ? 'episode' : 'episodes' }}
                                </p>
                            </div>
                        </component>
                    </li>
                </ul>
            </section>
        </template>
    </div>
</template>
