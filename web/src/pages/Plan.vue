<script setup lang="ts">
    import UAlert from '@nuxt/ui/components/Alert.vue';
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import UButton from '@nuxt/ui/components/Button.vue';
    import UEmpty from '@nuxt/ui/components/Empty.vue';
    import ULink from '@nuxt/ui/components/Link.vue';
    import { useQuery } from '@tanstack/vue-query';
    import { computed, ref } from 'vue';
    import { planQuery } from '@/api/queries';
    import ApplyPanel from '@/components/ApplyPanel.vue';
    import { typeColor } from '@/model/badges';
    import {
        filterOperations,
        OPERATION_ACTIONS,
        operationGroups,
        planChanged,
        summaryRows,
    } from '@/model/plan';

    const query = useQuery(planQuery);
    const action = ref('');

    const plan = computed(() => query.data.value);
    const operations = computed(() => plan.value?.operations ?? []);
    const groups = computed(() =>
        operationGroups(filterOperations(operations.value, action.value)),
    );
    const summary = computed(() =>
        plan.value === undefined ? [] : summaryRows(plan.value.summary),
    );
    const nothingToDo = computed(() => plan.value !== undefined && !planChanged(plan.value));

    const errorMessage = computed(() =>
        query.error.value instanceof Error
            ? query.error.value.message
            : 'The plan could not be built.',
    );

    function countOf(wanted: string): number {
        return operations.value.filter((operation) => operation.action === wanted).length;
    }
</script>

<template>
    <div class="flex flex-col gap-6">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight">Output preview</h1>
            <p class="mt-1 text-sm text-muted">
                What the reconcile would do to the output tree, before anything is written. The page
                itself is a dry run: nothing here touches the library until Apply.
            </p>
        </div>

        <p v-if="query.isPending.value" class="text-sm text-muted" role="status">
            Building the plan…
        </p>

        <u-alert
            color="error"
            variant="subtle"
            v-else-if="query.error.value"
            :description="errorMessage"
        />

        <template v-else-if="plan">
            <section aria-label="Plan counts" class="grid gap-3 sm:grid-cols-2 lg:grid-cols-5">
                <div
                    v-for="row in summary"
                    :key="row.label"
                    class="rounded-lg border border-default bg-elevated p-3"
                >
                    <p class="text-xs tracking-wide text-muted uppercase">{{ row.label }}</p>
                    <p class="mt-1 text-xl font-semibold">{{ row.value }}</p>
                </div>
            </section>

            <div
                class="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-default bg-elevated p-4"
            >
                <apply-panel />
                <p class="text-xs text-muted">
                    Applying relinks the stored matches; it does not rescan the sources.
                </p>
            </div>

            <u-empty v-if="nothingToDo" description="The manifest already matches the plan." />

            <template v-else>
                <fieldset class="flex flex-wrap items-center gap-2">
                    <legend class="sr-only">Action</legend>
                    <u-button
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        type="button"
                        :aria-pressed="action === ''"
                        @click="action = ''"
                    >
                        All ({{ operations.length }})
                    </u-button>
                    <u-button
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        v-for="name in OPERATION_ACTIONS"
                        :key="name"
                        type="button"
                        :aria-pressed="action === name"
                        :disabled="countOf(name) === 0"
                        @click="action = name"
                    >
                        {{ name }} ({{ countOf(name) }})
                    </u-button>
                </fieldset>

                <section
                    v-for="group in groups"
                    :key="group.action"
                    :aria-label="`${group.label} operations`"
                    class="rounded-lg border border-default bg-elevated"
                >
                    <h2 class="border-b border-default px-4 py-2 text-sm font-medium">
                        {{ group.label }}
                        <span class="text-muted">({{ group.operations.length }})</span>
                    </h2>
                    <ul class="divide-y divide-default">
                        <li
                            v-for="operation in group.operations"
                            :key="`${operation.action}:${operation.path}`"
                            class="flex flex-col gap-1 px-4 py-2 text-sm"
                        >
                            <div class="flex flex-wrap items-center gap-2">
                                <u-badge
                                    :color="typeColor(operation.kind)"
                                    variant="subtle"
                                    :label="operation.kind"
                                />
                                <span class="min-w-0 break-all">{{ operation.path }}</span>
                                <u-link
                                    v-if="operation.owner !== undefined"
                                    :to="`/releases/${operation.owner}`"
                                    class="ml-auto text-xs text-muted transition-colors hover:text-highlighted"
                                >
                                    release #{{ operation.owner }}
                                </u-link>
                            </div>
                            <p
                                v-if="operation.target_or_hash !== undefined"
                                class="text-xs break-all text-muted"
                            >
                                {{ operation.action === 'remove' ? 'was' : '→' }}
                                {{ operation.target_or_hash }}
                            </p>
                        </li>
                    </ul>
                </section>

                <section
                    v-if="plan.conflicts.length > 0"
                    aria-label="Conflicts"
                    class="rounded-lg border border-warning/40 bg-warning/10 p-4"
                >
                    <h2 class="text-sm font-medium">
                        Conflicts
                        <span class="text-muted">({{ plan.conflicts.length }})</span>
                    </h2>
                    <ul class="mt-2 flex flex-col gap-1 text-sm">
                        <li v-for="conflict in plan.conflicts" :key="conflict.path">
                            <span class="break-all">{{ conflict.path }}</span>
                            <span class="text-xs text-muted"> — {{ conflict.reason }}</span>
                        </li>
                    </ul>
                </section>

                <section
                    v-if="plan.skipped.length > 0"
                    aria-label="Skipped releases"
                    class="rounded-lg border border-default bg-elevated p-4"
                >
                    <h2 class="text-sm font-medium">
                        Skipped releases
                        <span class="text-muted">({{ plan.skipped.length }})</span>
                    </h2>
                    <ul class="mt-2 flex flex-col gap-1 text-sm">
                        <li v-for="entry in plan.skipped" :key="entry.release_id">
                            <u-link
                                :to="`/releases/${entry.release_id}`"
                                class="break-all transition-colors hover:text-highlighted"
                            >
                                {{ entry.rel_path }}
                            </u-link>
                            <span class="text-xs text-muted"> — {{ entry.reason }}</span>
                        </li>
                    </ul>
                </section>
            </template>
        </template>
    </div>
</template>
