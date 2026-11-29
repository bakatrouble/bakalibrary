<script setup lang="ts">
    import UBadge from '@nuxt/ui/components/Badge.vue';
    import UButton from '@nuxt/ui/components/Button.vue';
    import UCard from '@nuxt/ui/components/Card.vue';
    import UInput from '@nuxt/ui/components/Input.vue';
    import { computed, ref } from 'vue';
    import type { FileView } from '@/api/generated';
    import { typeColor } from '@/model/badges';
    import { fileTree, sidecarRows } from '@/model/files';
    import type { OverrideDraft } from '@/model/overrides';
    import { parsedName } from '@/model/parsed';

    const props = defineProps<{
        files: FileView[];
        draft: OverrideDraft;
        keyDrafts: Record<string, string>;
        busy: boolean;
    }>();

    const emit = defineEmits<{
        'key-input': [path: string, value: string];
        'key-save': [path: string];
        assign: [sidecarPath: string, videoPath: string];
    }>();

    const rows = computed(() => fileTree(props.files));
    const sidecars = computed(() => sidecarRows(props.files, props.draft.sidecars));
    const sidecarByPath = computed(
        () => new Map(sidecars.value.map((row) => [row.file.rel_path, row])),
    );

    const dragging = ref<string | undefined>();
    const overTarget = ref<string | undefined>();

    function isVideo(file: FileView | undefined): boolean {
        return file?.role === 'video';
    }

    function isSidecar(file: FileView | undefined): boolean {
        return file?.role === 'subtitle' || file?.role === 'audio';
    }

    function keyValue(file: FileView): string {
        return props.keyDrafts[file.rel_path] ?? props.draft.files[file.rel_path] ?? '';
    }

    function parsedLabel(file: FileView): string {
        const name = parsedName(file.parsed);
        const parts: string[] = [];
        if (name.season !== undefined) {
            parts.push(`s${name.season}`);
        }
        if (name.episode !== undefined) {
            const fraction = name.episode.hundredths === 0 ? '' : `.${name.episode.hundredths}`;
            parts.push(`e${name.episode.whole}${fraction}`);
        }
        if (name.title !== undefined) {
            parts.push(name.title);
        }
        return parts.join(' ');
    }

    function sidecarTarget(file: FileView): string {
        return sidecarByPath.value.get(file.rel_path)?.target?.rel_path ?? 'orphan';
    }

    function sidecarOverridden(file: FileView): boolean {
        return sidecarByPath.value.get(file.rel_path)?.overridden === true;
    }

    function onKeyInput(file: FileView, value: string | number): void {
        emit('key-input', file.rel_path, String(value));
    }

    function onDragStart(file: FileView | undefined, event: DragEvent): void {
        if (props.busy || file === undefined || !isSidecar(file) || event.dataTransfer === null) {
            return;
        }
        event.dataTransfer.setData('text/plain', file.rel_path);
        event.dataTransfer.effectAllowed = 'move';
        dragging.value = file.rel_path;
    }

    function onDragOver(file: FileView | undefined, event: DragEvent): void {
        if (file === undefined || !isVideo(file) || dragging.value === undefined) {
            return;
        }
        event.preventDefault();
        if (event.dataTransfer !== null) {
            event.dataTransfer.dropEffect = 'move';
        }
        overTarget.value = file.rel_path;
    }

    function onDrop(file: FileView | undefined, event: DragEvent): void {
        if (props.busy || file === undefined || !isVideo(file)) {
            return;
        }
        event.preventDefault();
        const sidecar = event.dataTransfer?.getData('text/plain') || dragging.value;
        dragging.value = undefined;
        overTarget.value = undefined;
        if (sidecar !== undefined && sidecar.length > 0) {
            emit('assign', sidecar, file.rel_path);
        }
    }

    function onDragEnd(): void {
        dragging.value = undefined;
        overTarget.value = undefined;
    }
</script>

<template>
    <u-card>
        <h2 class="text-sm font-medium">Files</h2>
        <p class="mt-1 text-xs text-muted">
            Drag a subtitle or audio file onto a video to move it; both the key and the move are
            saved as overrides.
        </p>
        <ul class="mt-3 flex flex-col gap-0.5">
            <li
                v-for="row in rows"
                :key="row.path"
                class="rounded-md"
                :class="[
                    row.file !== undefined && isVideo(row.file) ? 'py-1' : '',
                    overTarget === row.path ? 'bg-primary/15 ring-1 ring-primary/40' : '',
                ]"
                :draggable="!props.busy && row.file !== undefined && isSidecar(row.file)"
                @dragstart="onDragStart(row.file, $event)"
                @dragover="onDragOver(row.file, $event)"
                @drop="onDrop(row.file, $event)"
                @dragend="onDragEnd"
            >
                <div
                    v-if="row.kind === 'dir'"
                    class="py-0.5 text-sm font-medium text-muted"
                    :style="{ paddingLeft: `${row.depth * 1.25}rem` }"
                >
                    {{ row.name }}/
                </div>
                <div
                    v-else-if="row.file"
                    class="flex min-w-0 flex-col gap-0.5 text-sm"
                    :style="{ paddingLeft: `${row.depth * 1.25}rem` }"
                >
                    <div class="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
                        <span class="min-w-0 flex-1 break-all">{{ row.name }}</span>
                        <u-badge
                            variant="subtle"
                            :color="typeColor(row.file.role)"
                            :label="row.file.role"
                        />
                        <span v-if="parsedLabel(row.file)" class="text-xs text-muted">
                            {{ parsedLabel(row.file) }}
                        </span>
                        <template v-if="isVideo(row.file)">
                            <div class="ml-auto flex items-center gap-1 text-xs text-muted">
                                <span>key</span>
                                <u-input
                                    :model-value="keyValue(row.file)"
                                    placeholder="s01e02"
                                    class="w-24"
                                    :disabled="props.busy"
                                    @update:model-value="onKeyInput(row.file, $event)"
                                />
                            </div>
                            <u-button
                                :loading="props.busy"
                                color="neutral"
                                variant="outline"
                                size="sm"
                                type="button"
                                :disabled="props.busy"
                                @click="emit('key-save', row.file.rel_path)"
                            >
                                Save key
                            </u-button>
                        </template>
                    </div>
                    <p v-if="isSidecar(row.file)" class="text-xs break-all text-muted">
                        → {{ sidecarTarget(row.file) }}
                        <span v-if="sidecarOverridden(row.file)">(override)</span>
                    </p>
                </div>
            </li>
        </ul>
    </u-card>
</template>
