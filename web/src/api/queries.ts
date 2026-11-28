// Shared vue-query keys and read (GET) query definitions. The key factory is
// the single source of truth: the SSE cache invalidation maps engine event
// kinds onto these prefixes, and pages must use the same keys.
import { queryOptions } from '@tanstack/vue-query';
import { type StatsView, stats as statsSdk } from './generated';

/** Every key the app reads. Detail keys nest under their collection key. */
export const queryKeys = {
    stats: ['stats'],
    activity: ['activity'],
    releases: ['releases'],
    release: (id: number) => ['releases', id],
    review: ['review'],
    problems: ['problems'],
    library: ['library'],
    plan: ['plan'],
    config: ['config'],
    overrides: ['overrides'],
    search: ['search'],
} as const;

/** A failed API call, with the status when the server answered. */
export class ApiError extends Error {
    readonly status?: number;

    constructor(message: string, status?: number) {
        super(message);
        this.name = 'ApiError';
        this.status = status;
    }
}

async function readStats(): Promise<StatsView> {
    const result = await statsSdk();
    if (result.data !== undefined) {
        return result.data;
    }
    if (result.response === undefined) {
        throw new ApiError('The server could not be reached.');
    }
    throw new ApiError(`Stats failed (HTTP ${result.response.status}).`, result.response.status);
}

/** GET /api/stats: the Dashboard's one call. */
export const statsQuery = queryOptions({
    queryKey: queryKeys.stats,
    queryFn: readStats,
    staleTime: 30_000,
});
