import { beforeEach, describe, expect, it, vi } from 'vitest';
import { detail, list, listSources, queue } from './generated';
import { ApiError, releaseListOptions, releaseQuery, reviewQuery, sourcesQuery } from './queries';

vi.mock('@/api/generated', () => ({
    acceptMatch: vi.fn(),
    search: vi.fn(),
    writeOverride: vi.fn(),
    stats: vi.fn(),
    queue: vi.fn(),
    detail: vi.fn(),
    list: vi.fn(),
    listSources: vi.fn(),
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
