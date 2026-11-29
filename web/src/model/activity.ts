// The Activity page's pure helpers: the query the filters produce, the one-line
// headline of an event and its payload as readable lines.

import type { EventView } from '@/api/generated';

/** What the Activity page filters on. */
export interface ActivityFilters {
    limit: number;
    releaseId?: number;
    kinds: string[];
    /** The id the next page starts below: the last event of the page before. */
    before?: number;
}

/** The page's page-size choices. */
export const ACTIVITY_LIMITS = [20, 50, 100, 250, 500] as const;

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** The query string the activity route takes for these filters. */
export function activityQuery(filters: ActivityFilters): {
    limit: number;
    release_id?: number;
    kind?: string;
    before?: number;
} {
    const query: { limit: number; release_id?: number; kind?: string; before?: number } = {
        limit: filters.limit,
    };
    if (filters.before !== undefined) {
        query.before = filters.before;
    }
    if (filters.releaseId !== undefined) {
        query.release_id = filters.releaseId;
    }
    if (filters.kinds.length > 0) {
        query.kind = [...filters.kinds].sort().join(',');
    }
    return query;
}

/** The person an event records, when the action came from one. */
export function eventActor(event: EventView): string | undefined {
    const payload = isRecord(event.payload) ? event.payload : {};
    return typeof payload.actor === 'string' && payload.actor.length > 0
        ? payload.actor
        : undefined;
}

/**
 * The one-line subject of an event.
 *
 * The engine's payloads name a release path, a provider ref, an override key
 * or an error; the first one present is the useful headline. A payload with
 * none of them gets no headline rather than a JSON blob in the list.
 */
export function eventHeadline(event: EventView): string {
    const payload = isRecord(event.payload) ? event.payload : {};
    for (const key of ['rel_path', 'path', 'ref', 'key', 'error']) {
        const value = payload[key];
        if (typeof value === 'string' && value.length > 0) {
            return value;
        }
    }
    const count = payload.imported ?? payload.releases ?? payload.written ?? payload.files;
    return typeof count === 'number' ? `${count}` : '';
}

/** The payload as indented JSON, for the expanded row. */
export function prettyPayload(payload: unknown): string {
    try {
        return JSON.stringify(payload, null, 2);
    } catch {
        return String(payload);
    }
}

/** The event kind as a group name (`release.matched` → `release`). */
export function kindGroup(kind: string): string {
    return kind.split('.', 1)[0] ?? kind;
}

/** The label an event kind gets in the filter list. */
export function kindLabel(kind: string): string {
    return kind.replaceAll('.', ' ');
}
