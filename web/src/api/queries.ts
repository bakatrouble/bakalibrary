// Shared vue-query keys and read (GET) query definitions. The key factory is
// the single source of truth: the SSE cache invalidation maps engine event
// kinds onto these prefixes, and pages must use the same keys.
import { queryOptions } from '@tanstack/vue-query';
import { type ActivityFilters, activityQuery } from '@/model/activity';
import {
    type CleanupView,
    detail,
    type EventView,
    activity as fetchActivity,
    cleanup as fetchCleanup,
    config as fetchConfig,
    library as fetchLibrary,
    preview as fetchPlan,
    problems as fetchProblems,
    type LibraryView,
    list,
    listSources,
    listTrash,
    type PlanView,
    type ProblemsView,
    queue,
    type ReleaseDetail,
    type ReleaseSummary,
    type ReviewView,
    type SourceRootView,
    type StatsView,
    stats,
    type TrashItemView,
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
    cleanup: ['cleanup'],
    trash: ['trash'],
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

async function readProblems(): Promise<ProblemsView> {
    return unwrap(await fetchProblems(), 'Loading the problems');
}

async function readLibrary(): Promise<LibraryView> {
    return unwrap(await fetchLibrary(), 'Loading the library');
}

async function readCleanup(): Promise<CleanupView> {
    return unwrap(await fetchCleanup(), 'Loading the cleanup list');
}

async function readTrash(): Promise<TrashItemView[]> {
    return unwrap(await listTrash(), 'Loading the trash');
}

async function readPlan(): Promise<PlanView> {
    return unwrap(await fetchPlan(), 'Building the plan');
}

async function readConfig(): Promise<unknown> {
    return unwrap(await fetchConfig(), 'Loading the configuration');
}

async function readActivity(filters: ActivityFilters): Promise<EventView[]> {
    return unwrap(await fetchActivity({ query: activityQuery(filters) }), 'Loading the activity');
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

/** GET /api/problems: orphans, duplicates, conflicts, skips and failures. */
export const problemsQuery = queryOptions({
    queryKey: queryKeys.problems,
    queryFn: readProblems,
    staleTime: 30_000,
});

/** GET /api/library: the manifest tree as Jellyfin sees it. */
export const libraryQuery = queryOptions({
    queryKey: queryKeys.library,
    queryFn: readLibrary,
    staleTime: 10_000,
});

/** GET /api/cleanup: the video-less folders and orphan loose sidecars. */
export const cleanupQuery = queryOptions({
    queryKey: queryKeys.cleanup,
    queryFn: readCleanup,
    staleTime: 30_000,
});

/** GET /api/trash: the paths currently in the cleanup trash. */
export const trashQuery = queryOptions({
    queryKey: queryKeys.trash,
    queryFn: readTrash,
    staleTime: 10_000,
});

/** GET /api/plan: the reconcile's operations and conflicts, without writing. */
export const planQuery = queryOptions({
    queryKey: queryKeys.plan,
    queryFn: readPlan,
    staleTime: 30_000,
});

/** GET /api/config: the redacted configuration; it only changes on restart. */
export const configQuery = queryOptions({
    queryKey: queryKeys.config,
    queryFn: readConfig,
    staleTime: 300_000,
});

/** GET /api/activity with the page's filters in the key. */
export function activityOptions(filters: ActivityFilters) {
    return {
        queryKey: [...queryKeys.activity, filters] as const,
        queryFn: () => readActivity(filters),
        staleTime: 5_000,
    };
}

/** GET /api/releases with the page's filters in the key. */
export function releaseListOptions(filters: ReleaseFilters) {
    return {
        queryKey: [...queryKeys.releases, 'list', filters] as const,
        queryFn: () => readReleases(filters),
        staleTime: 5_000,
    };
}
