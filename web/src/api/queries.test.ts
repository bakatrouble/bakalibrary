import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
    activity,
    cleanup,
    config,
    detail,
    library,
    list,
    listSources,
    listTrash,
    preview,
    problems,
    queue,
} from './generated';
import {
    ApiError,
    activityOptions,
    cleanupQuery,
    configQuery,
    libraryQuery,
    planQuery,
    problemsQuery,
    releaseListOptions,
    releaseQuery,
    reviewQuery,
    sourcesQuery,
    trashQuery,
} from './queries';

vi.mock('@/api/generated', () => ({
    acceptMatch: vi.fn(),
    activity: vi.fn(),
    apply: vi.fn(),
    cleanup: vi.fn(),
    config: vi.fn(),
    detail: vi.fn(),
    exportOverrides: vi.fn(),
    importOverrides: vi.fn(),
    library: vi.fn(),
    list: vi.fn(),
    listSources: vi.fn(),
    listTrash: vi.fn(),
    preview: vi.fn(),
    problems: vi.fn(),
    purge: vi.fn(),
    queue: vi.fn(),
    restore: vi.fn(),
    search: vi.fn(),
    stats: vi.fn(),
    trash: vi.fn(),
    writeOverride: vi.fn(),
}));

beforeEach(() => {
    vi.clearAllMocks();
});

/** The query functions take no argument; the query client passes one. */
function run(fn: unknown): Promise<unknown> {
    return (fn as () => Promise<unknown>)();
}

describe('releaseListOptions', () => {
    it('puts the filters in the key and maps them onto the query string', async () => {
        vi.mocked(list).mockResolvedValue({ data: [] } as never);

        const options = releaseListOptions({ state: 'review', rootId: 2, kind: 'movie', q: 'x' });
        const rows = await run(options.queryFn);

        expect(rows).toEqual([]);
        expect(options.queryKey).toEqual([
            'releases',
            'list',
            { state: 'review', rootId: 2, kind: 'movie', q: 'x' },
        ]);
        expect(list).toHaveBeenCalledWith({
            query: { state: 'review', root_id: 2, kind: 'movie', q: 'x' },
        });
    });

    it('sends undefined for a filter the page left alone', async () => {
        vi.mocked(list).mockResolvedValue({ data: [] } as never);

        await run(releaseListOptions({}).queryFn);

        expect(list).toHaveBeenCalledWith({
            query: { state: undefined, root_id: undefined, kind: undefined, q: undefined },
        });
    });
});

describe('detail queries', () => {
    it('nests the release key under the collection and loads by id', async () => {
        vi.mocked(detail).mockResolvedValue({ data: {} } as never);

        const options = releaseQuery(10);

        expect(options.queryKey).toEqual(['releases', 10]);
        await run(options.queryFn);
        expect(detail).toHaveBeenCalledWith({ path: { id: 10 } });
    });

    it('keys the review queue and the source roots', async () => {
        vi.mocked(queue).mockResolvedValue({ data: { items: [] } } as never);
        vi.mocked(listSources).mockResolvedValue({ data: [] } as never);

        expect(reviewQuery.queryKey).toEqual(['review']);
        expect(sourcesQuery.queryKey).toEqual(['sources']);
        expect(await run(reviewQuery.queryFn)).toEqual({ items: [] });
        expect(await run(sourcesQuery.queryFn)).toEqual([]);
    });
});

describe('ApiError', () => {
    it('keeps the status the constructor was given', () => {
        const error = new ApiError('nope', 404);

        expect(error.message).toBe('nope');
        expect(error.status).toBe(404);
        expect(error.name).toBe('ApiError');
    });
});

describe('page queries', () => {
    it('keys and loads the problems, library and plan', async () => {
        const problemsView = {
            orphans: [],
            duplicates: [],
            conflicts: [],
            skipped: [],
            failed_events: [],
        };
        const libraryView = { output: '/library', entries: [], releases: [] };
        const planView = {
            operations: [],
            conflicts: [],
            summary: {
                releases: 0,
                create: 0,
                retarget: 0,
                remove: 0,
                conflicts: 0,
                skipped: 0,
                duplicates: 0,
                fonts_linked: 0,
                fonts_skipped: 0,
                font_issues: 0,
                fonts_bytes: 0,
            },
            skipped: [],
        };
        vi.mocked(problems).mockResolvedValue({ data: problemsView } as never);
        vi.mocked(library).mockResolvedValue({ data: libraryView } as never);
        vi.mocked(preview).mockResolvedValue({ data: planView } as never);

        expect(problemsQuery.queryKey).toEqual(['problems']);
        expect(libraryQuery.queryKey).toEqual(['library']);
        expect(planQuery.queryKey).toEqual(['plan']);
        expect(await run(problemsQuery.queryFn)).toEqual(problemsView);
        expect(await run(libraryQuery.queryFn)).toEqual(libraryView);
        expect(await run(planQuery.queryFn)).toEqual(planView);
        expect(problems).toHaveBeenCalledWith();
        expect(library).toHaveBeenCalledWith();
        expect(preview).toHaveBeenCalledWith();
    });

    it('keys and loads the cleanup list and the trash', async () => {
        const cleanupView = { enabled: true, min_age_hours: 24, rows: [] };
        const trashItems = [
            {
                id: 1,
                root_id: 1,
                original_rel_path: 'Show',
                size: 10,
                file_count: 1,
                reason: 'sidecars_only',
                trashed_at: '2026-01-01T00:00:00Z',
                purge_after: '2026-01-31T00:00:00Z',
                state: 'trashed',
            },
        ];
        vi.mocked(cleanup).mockResolvedValue({ data: cleanupView } as never);
        vi.mocked(listTrash).mockResolvedValue({ data: trashItems } as never);

        expect(cleanupQuery.queryKey).toEqual(['cleanup']);
        expect(trashQuery.queryKey).toEqual(['trash']);
        expect(await run(cleanupQuery.queryFn)).toEqual(cleanupView);
        expect(await run(trashQuery.queryFn)).toEqual(trashItems);
        expect(cleanup).toHaveBeenCalledWith();
        expect(listTrash).toHaveBeenCalledWith();
    });

    it('keys and loads the configuration', async () => {
        vi.mocked(config).mockResolvedValue({ data: { output: '/library' } } as never);

        expect(configQuery.queryKey).toEqual(['config']);
        expect(await run(configQuery.queryFn)).toEqual({ output: '/library' });
        expect(config).toHaveBeenCalledWith();
    });

    it('puts the activity filters in the key and the query string', async () => {
        vi.mocked(activity).mockResolvedValue({ data: [] } as never);

        const options = activityOptions({
            limit: 100,
            releaseId: 7,
            kinds: ['sync.applied', 'release.failed'],
        });
        expect(options.queryKey).toEqual([
            'activity',
            { limit: 100, releaseId: 7, kinds: ['sync.applied', 'release.failed'] },
        ]);
        expect(await run(options.queryFn)).toEqual([]);
        expect(activity).toHaveBeenCalledWith({
            query: {
                limit: 100,
                release_id: 7,
                kind: 'release.failed,sync.applied',
            },
        });
    });
});
