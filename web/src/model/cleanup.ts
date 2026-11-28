// The cleanup page's pure helpers: reason and role labels, the selection the
// trash action sends, and the summary above the confirmation.

import type { CleanupRowView } from '@/api/generated';
import { formatBytes } from '@/model/plan';

/** The reason labels the page shows; an unknown reason keeps its own name. */
const REASON_LABELS: Record<string, string> = {
    empty: 'empty',
    sidecars_only: 'sidecars only',
    ignored_files_only: 'ignored files only',
    loose_sidecar: 'loose sidecar',
};

/** One role's singular and plural labels. */
const ROLE_LABELS: Record<string, [string, string]> = {
    video: ['video', 'videos'],
    subtitle: ['subtitle', 'subtitles'],
    audio: ['audio track', 'audio tracks'],
    font: ['font', 'fonts'],
    extra: ['extra', 'extras'],
    image: ['image', 'images'],
    ignored: ['ignored file', 'ignored files'],
};

/** The row's reason as a person reads it. */
export function reasonLabel(reason: string): string {
    return REASON_LABELS[reason] ?? reason;
}

/** A stable key for one row, unique across source roots. */
export function rowKey(row: Pick<CleanupRowView, 'root_id' | 'rel_path'>): string {
    return `${row.root_id}:${row.rel_path}`;
}

/** The role counts as one line: "12 subtitles · 1 audio track". */
export function roleSummary(roles: Record<string, number>): string {
    return Object.entries(roles)
        .filter(([, count]) => count > 0)
        .map(([role, count]) => {
            const [one, many] = ROLE_LABELS[role] ?? [role, `${role}s`];
            return `${count} ${count === 1 ? one : many}`;
        })
        .join(' · ');
}

/** The rows the current selection names, in list order. */
export function selectedRows(
    rows: CleanupRowView[],
    selected: ReadonlySet<string>,
): CleanupRowView[] {
    return rows.filter((row) => selected.has(rowKey(row)));
}

/** What the confirmation dialog states about the selection. */
export interface SelectionSummary {
    /** How many rows are selected. */
    count: number;
    /** Their total size in bytes. */
    bytes: number;
    /** Their total file count. */
    files: number;
    /** The total size as a person reads it. */
    size: string;
}

/** The counts and the readable size of one selection. */
export function selectionSummary(rows: CleanupRowView[]): SelectionSummary {
    const bytes = rows.reduce((total, row) => total + row.size, 0);
    return {
        count: rows.length,
        bytes,
        files: rows.reduce((total, row) => total + row.file_count, 0),
        size: formatBytes(bytes),
    };
}

/** Whether the trash button may run: something selectable is chosen and the
 * server allows the action. */
export function canTrash(enabled: boolean, rows: CleanupRowView[]): boolean {
    return enabled && rows.length > 0;
}
