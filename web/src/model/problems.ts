// The Problems page's pure helpers: library slots as text, duplicate rows with
// the release ids a switch-in needs, and provider failure messages.

import type { DuplicateView, EventView, ProblemsView, ReleaseSummary } from '@/api/generated';

/** One duplicate, with either release resolved to its store id. */
export interface DuplicateRow {
    slot: string;
    winner: string;
    duplicate: string;
    reason: string;
    winnerId?: number;
    duplicateId?: number;
}

/** The counts the page shows above its sections. */
export interface ProblemCounts {
    failures: number;
    duplicates: number;
    conflicts: number;
    skipped: number;
    orphans: number;
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function providerRef(value: unknown): string | undefined {
    return typeof value === 'string' && value.length > 0 ? value : undefined;
}

function episodeKey(value: unknown): string | undefined {
    if (!isRecord(value)) {
        return undefined;
    }
    const season = value.season;
    const episode = value.episode;
    if (typeof season !== 'number' || typeof episode !== 'number') {
        return undefined;
    }
    return `s${String(season).padStart(2, '0')}e${String(episode).padStart(2, '0')}`;
}

/**
 * The library slot as a person reads it.
 *
 * The matcher writes a tagged object: a film names its provider ref, an
 * episode names its show and key. Anything else is shown as JSON rather than
 * dropped.
 */
export function slotText(slot: unknown): string {
    if (!isRecord(slot)) {
        return String(slot);
    }
    if (slot.kind === 'movie') {
        const reference = providerRef(slot.provider);
        return reference === undefined ? 'Movie' : `Movie ${reference}`;
    }
    if (slot.kind === 'episode') {
        const show = providerRef(slot.show);
        const key = episodeKey(slot.key);
        if (key !== undefined && show !== undefined) {
            return `Episode ${key} of ${show}`;
        }
        if (key !== undefined) {
            return `Episode ${key}`;
        }
        return show === undefined ? 'Episode' : `Episode of ${show}`;
    }
    return JSON.stringify(slot);
}

/** The ranking reason as a short phrase. */
export function reasonLabel(reason: string): string {
    switch (reason) {
        case 'source':
            return 'source rank';
        case 'resolution':
            return 'resolution';
        case 'version':
            return 'version';
        case 'override':
            return 'override';
        case 'tie':
            return 'tie';
        default:
            return reason;
    }
}

/**
 * Resolve every duplicate's two release paths to store ids.
 *
 * The matching pass names releases by path. An override is keyed by the path
 * too, so any release with that path can carry the switch-in write.
 */
export function duplicateRows(
    duplicates: DuplicateView[],
    releases: Pick<ReleaseSummary, 'id' | 'rel_path'>[],
): DuplicateRow[] {
    const ids = new Map<string, number>();
    for (const release of releases) {
        if (!ids.has(release.rel_path)) {
            ids.set(release.rel_path, release.id);
        }
    }
    return duplicates.map((duplicate) => {
        const row: DuplicateRow = {
            slot: slotText(duplicate.slot),
            winner: duplicate.winner,
            duplicate: duplicate.duplicate,
            reason: duplicate.reason,
        };
        const winnerId = ids.get(duplicate.winner);
        if (winnerId !== undefined) {
            row.winnerId = winnerId;
        }
        const duplicateId = ids.get(duplicate.duplicate);
        if (duplicateId !== undefined) {
            row.duplicateId = duplicateId;
        }
        return row;
    });
}

/** The provider's own message from a failure event. */
export function failureDetail(event: EventView): string {
    const payload = isRecord(event.payload) ? event.payload : {};
    for (const key of ['error', 'message', 'reason', 'detail']) {
        const value = payload[key];
        if (typeof value === 'string' && value.length > 0) {
            return value;
        }
    }
    return JSON.stringify(event.payload);
}

/** The release path a failure event names, when it carries one. */
export function failurePath(event: EventView): string | undefined {
    const payload = isRecord(event.payload) ? event.payload : {};
    return typeof payload.rel_path === 'string' ? payload.rel_path : undefined;
}

/** The number of rows in each section. */
export function problemCounts(problems: ProblemsView): ProblemCounts {
    return {
        failures: problems.failed_events.length,
        duplicates: problems.duplicates.length,
        conflicts: problems.conflicts.length,
        skipped: problems.skipped.length,
        orphans: problems.orphans.length,
    };
}

/** Whether every section is empty. */
export function problemsEmpty(problems: ProblemsView): boolean {
    const counts = problemCounts(problems);
    return Object.values(counts).every((count) => count === 0);
}
