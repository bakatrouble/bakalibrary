// Shared vue-query keys and read (GET) query definitions. The key factory is
// the single source of truth: the SSE cache invalidation maps engine event
// kinds onto these prefixes, and pages must use the same keys.
import { queryOptions } from '@tanstack/vue-query';
import {
    detail,
    list,
    listSources,
    queue,
    type ReleaseDetail,
    type ReleaseSummary,
    type ReviewView,
    type SourceRootView,
    type StatsView,
    stats,
} from './generated';

/** Every key the app reads. Detail keys nest under their collection key. */
export const queryKeys = {
    stats: ['stats'],
    activity: ['activity'],
    releases: ['releases'],
    release: (id: number) => ['releases', id],
    review: ['review'],
    sources: ['sources'],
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

type ApiResult<T> = { data?: T; error?: unknown; response?: Response };

/** The server's problem detail, when it sent one. */
export function problemDetail(error: unknown): string | undefined {
    if (typeof error !== 'object' || error === null || !('detail' in error)) {
        return undefined;
    }
    const detail = (error as { detail: unknown }).detail;
    return typeof detail === 'string' && detail.length > 0 ? detail : undefined;
}

/** Unwrap one generated client result, or throw an [`ApiError`]. */
export async function unwrap<T>(result: ApiResult<T>, action: string): Promise<T> {
    if (result.data !== undefined) {
        // The generic cannot say that T excludes `undefined`; the API's
        // success payloads never do, and the branch above checked the value.
        return result.data as T;
    }
    if (result.response === undefined) {
        throw new ApiError(`${action} failed: the server could not be reached.`);
    }
    throw new ApiError(
        problemDetail(result.error) ?? `${action} failed (HTTP ${result.response.status}).`,
        result.response.status,
    );
}

/** The filters the Releases page sends. */
export interface ReleaseFilters {
    state?: string;
    rootId?: number;
    kind?: string;
    q?: string;
}

async function readStats(): Promise<StatsView> {
    return unwrap(await stats(), 'Loading the server status');
}

async function readReview(): Promise<ReviewView> {
    return unwrap(await queue(), 'Loading the review queue');
}

async function readRelease(id: number): Promise<ReleaseDetail> {
    return unwrap(await detail({ path: { id } }), `Loading release ${id}`);
}

async function readReleases(filters: ReleaseFilters): Promise<ReleaseSummary[]> {
    return unwrap(
        await list({
            query: {
                state: filters.state,
                root_id: filters.rootId,
                kind: filters.kind,
                q: filters.q,
            },
        }),
        'Loading releases',
    );
}

async function readSources(): Promise<SourceRootView[]> {
    return unwrap(await listSources(), 'Loading source roots');
}

/** GET /api/stats: the Dashboard's one call. */
export const statsQuery = queryOptions({
    queryKey: queryKeys.stats,
    queryFn: readStats,
    staleTime: 30_000,
});

/** GET /api/review: the queue of releases waiting for a person. */
export const reviewQuery = queryOptions({
    queryKey: queryKeys.review,
    queryFn: readReview,
    staleTime: 5_000,
});

/** GET /api/sources: the roots the Releases filter names. */
export const sourcesQuery = queryOptions({
    queryKey: queryKeys.sources,
    queryFn: readSources,
    staleTime: 60_000,
});

/** GET /api/releases/{id}: one release with its files and override. */
export function releaseQuery(id: number) {
    return queryOptions({
        queryKey: queryKeys.release(id),
        queryFn: () => readRelease(id),
        staleTime: 5_000,
    });
}

/** GET /api/releases with the page's filters in the key. */
export function releaseListOptions(filters: ReleaseFilters) {
    return {
        queryKey: [...queryKeys.releases, 'list', filters] as const,
        queryFn: () => readReleases(filters),
        staleTime: 5_000,
    };
}
