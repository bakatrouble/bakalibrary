<script setup lang="ts">
    import UAlert from '@nuxt/ui/components/Alert.vue';
    import UButton from '@nuxt/ui/components/Button.vue';
    import UCard from '@nuxt/ui/components/Card.vue';
    import UEmpty from '@nuxt/ui/components/Empty.vue';
    import UFileUpload from '@nuxt/ui/components/FileUpload.vue';
    import UTable from '@nuxt/ui/components/Table.vue';
    import { useQuery, useQueryClient } from '@tanstack/vue-query';
    import { computed, ref } from 'vue';
    import { exportOverrideRules, importOverrideRules } from '@/api/actions';
    import { configQuery } from '@/api/queries';
    import {
        configEmpty,
        flattenConfig,
        OVERRIDES_FILE_NAME,
        parseOverrideRules,
    } from '@/model/settings';
    import { reportUiError } from '@/telemetry/ui-error';

    const client = useQueryClient();
    const query = useQuery(configQuery);
    const busy = ref(false);
    const error = ref<string | undefined>();
    const notice = ref<string | undefined>();

    const configColumns = [
        { accessorKey: 'path', header: 'Key' },
        { accessorKey: 'value', header: 'Value' },
    ];
    const rows = computed(() =>
        query.data.value === undefined ? [] : flattenConfig(query.data.value),
    );
    const empty = computed(() => query.data.value !== undefined && configEmpty(query.data.value));
    const errorMessage = computed(() =>
        query.error.value instanceof Error
            ? query.error.value.message
            : 'The configuration could not be loaded.',
    );

    function fail(message: string): void {
        error.value = message;
        notice.value = undefined;
        reportUiError('settings', message);
    }

    async function exportRules(): Promise<void> {
        busy.value = true;
        error.value = undefined;
        notice.value = undefined;
        try {
            const rules = await exportOverrideRules();
            const blob = new Blob([JSON.stringify(rules, null, 2)], {
                type: 'application/json',
            });
            const url = URL.createObjectURL(blob);
            const anchor = document.createElement('a');
            anchor.href = url;
            anchor.download = OVERRIDES_FILE_NAME;
            anchor.click();
            URL.revokeObjectURL(url);
            notice.value = `Exported ${rules.length} override rule(s).`;
        } catch (cause) {
            fail(cause instanceof Error ? cause.message : 'The export failed.');
        } finally {
            busy.value = false;
        }
    }

    // The upload is remounted after each import, which clears its selection.
    const uploadKey = ref(0);

    async function importFile(value: unknown): Promise<void> {
        const chosen = Array.isArray(value) ? value[0] : value;
        if (!(chosen instanceof File)) {
            return;
        }
        const file = chosen;
        busy.value = true;
        error.value = undefined;
        notice.value = undefined;
        try {
            const rules = parseOverrideRules(await file.text());
            const imported = await importOverrideRules(client, rules);
            notice.value = `Imported ${imported} override rule(s).`;
        } catch (cause) {
            fail(cause instanceof Error ? cause.message : 'The import failed.');
        } finally {
            busy.value = false;
            uploadKey.value += 1;
        }
    }
</script>

<template>
    <div class="flex flex-col gap-6">
        <div>
            <h1 class="text-2xl font-semibold tracking-tight">Settings</h1>
            <p class="mt-1 text-sm text-muted">
                The merged configuration, read-only. The server removes the provider keys and the
                proxy credentials before it sends this page, and an environment value is shown, not
                hidden.
            </p>
        </div>

        <p v-if="query.isPending.value" class="text-sm text-muted" role="status">
            Loading the configuration…
        </p>

        <u-alert
            color="error"
            variant="subtle"
            v-else-if="query.error.value"
            :description="errorMessage"
        />

        <template v-else>
            <u-empty v-if="empty" description="The daemon runs on defaults." />

            <u-table
                v-else
                :data="rows"
                :columns="configColumns"
                class="rounded-lg border border-default bg-elevated"
            />

            <u-card aria-label="Override rules">
                <h2 class="text-sm font-medium">Override rules</h2>
                <p class="mt-1 text-sm text-muted">
                    Export every rule as JSON, or import a file. An import merges by key: a rule in
                    the file replaces the stored rule with the same key, and the rules the file
                    omits stay. The rules apply on the next pipeline pass.
                </p>
                <div class="mt-3 flex flex-wrap items-center gap-3">
                    <u-button
                        color="neutral"
                        variant="outline"
                        size="sm"
                        type="button"
                        :disabled="busy"
                        @click="exportRules"
                    >
                        Export overrides
                    </u-button>
                    <u-file-upload
                        :key="uploadKey"
                        accept="application/json,.json"
                        variant="button"
                        label="Import overrides"
                        description="A JSON file of override rules"
                        :disabled="busy"
                        @update:model-value="importFile"
                    />
                </div>
                <p v-if="error" class="mt-2 text-xs text-error" role="alert">{{ error }}</p>
                <p v-else-if="notice" class="mt-2 text-xs text-muted">{{ notice }}</p>
            </u-card>
        </template>
    </div>
</template>
