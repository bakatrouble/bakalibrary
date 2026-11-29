<script setup lang="ts">
    import UApp from '@nuxt/ui/components/App.vue';
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import ULink from '@nuxt/ui/components/Link.vue';
    import UToaster from '@nuxt/ui/components/Toaster.vue';
    import { useQuery } from '@tanstack/vue-query';
    import { computed } from 'vue';
    import { reviewQuery } from '@/api/queries';
    import { useEngineEvents } from './realtime/useEngineEvents';

    // One stream for the lifetime of the app; every page shares it through the
    // query cache, so a page never opens its own subscription.
    const { status } = useEngineEvents();

    // Releases waiting for a decision; the nav link shows the count when any.
    const review = useQuery(reviewQuery);
    const pendingReview = computed(() => review.data.value?.items.length ?? 0);

    const statusColor = computed(() => {
        switch (status.value) {
            case 'live':
                return 'success';
            case 'offline':
                return 'error';
            default:
                return 'neutral';
        }
    });

    const statusLabel = computed(() => {
        switch (status.value) {
            case 'live':
                return 'Live';
            case 'offline':
                return 'Reconnecting';
            default:
                return 'Connecting';
        }
    });
</script>

<template>
    <u-app>
        <div class="flex min-h-screen flex-col bg-default text-default">
            <header class="border-b border-default">
                <div
                    class="mx-auto flex min-h-12 max-w-6xl flex-wrap items-center justify-between gap-2 px-4 py-1.5"
                >
                    <div class="flex items-center gap-4 text-sm">
                        <u-link to="/" class="flex items-center gap-2 font-semibold">
                            <img src="/favicon.svg" alt="" width="24" height="24" class="size-6">
                            bakalibrary
                        </u-link>
                        <nav aria-label="Main" class="flex flex-wrap items-center gap-x-3 gap-y-1">
                            <u-link
                                to="/review"
                                class="inline-flex items-center gap-1.5 transition-colors hover:text-highlighted"
                                :class="
                                    pendingReview > 0 ? 'font-medium text-warning' : 'text-muted'
                                "
                                active-class="text-highlighted"
                            >
                                Review
                                <u-badge
                                    v-if="pendingReview > 0"
                                    color="warning"
                                    variant="solid"
                                    :label="String(pendingReview)"
                                />
                            </u-link>
                            <u-link
                                to="/releases"
                                class="text-muted transition-colors hover:text-highlighted"
                                active-class="text-highlighted"
                            >
                                Releases
                            </u-link>
                            <u-link
                                to="/library"
                                class="text-muted transition-colors hover:text-highlighted"
                                active-class="text-highlighted"
                            >
                                Library
                            </u-link>
                            <u-link
                                to="/grid"
                                class="text-muted transition-colors hover:text-highlighted"
                                active-class="text-highlighted"
                            >
                                Grid
                            </u-link>
                            <u-link
                                to="/plan"
                                class="text-muted transition-colors hover:text-highlighted"
                                active-class="text-highlighted"
                            >
                                Output
                            </u-link>
                            <u-link
                                to="/problems"
                                class="text-muted transition-colors hover:text-highlighted"
                                active-class="text-highlighted"
                            >
                                Problems
                            </u-link>
                            <u-link
                                to="/cleanup"
                                class="text-muted transition-colors hover:text-highlighted"
                                active-class="text-highlighted"
                            >
                                Cleanup
                            </u-link>
                            <u-link
                                to="/activity"
                                class="text-muted transition-colors hover:text-highlighted"
                                active-class="text-highlighted"
                            >
                                Activity
                            </u-link>
                            <u-link
                                to="/settings"
                                class="text-muted transition-colors hover:text-highlighted"
                                active-class="text-highlighted"
                            >
                                Settings
                            </u-link>
                        </nav>
                    </div>
                    <div class="flex items-center gap-4 text-sm">
                        <u-badge :color="statusColor" variant="subtle" :label="statusLabel" />
                        <a
                            href="/api/openapi.yaml"
                            class="text-muted transition-colors hover:text-highlighted"
                        >
                            API document
                        </a>
                    </div>
                </div>
            </header>
            <main class="mx-auto w-full max-w-6xl flex-1 px-4 py-8">
                <router-view />
            </main>
        </div>
        <u-toaster />
    </u-app>
</template>
