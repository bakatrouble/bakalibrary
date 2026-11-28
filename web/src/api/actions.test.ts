import { QueryClient } from '@tanstack/vue-query';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
    acceptMatch,
    type ReleaseDetail,
    type SearchView,
    search,
    writeOverride,
} from '@/api/generated';
import { acceptCandidate, pinReference, saveOverrides, searchProvider } from './actions';
import { ApiError } from './queries';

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

const detail = {
    release: {
        id: 10,
        root_id: 1,
        rel_path: 'Anime/Show',
        state: 'matched',
        parsed: {},
        last_scan_at: '2026-01-01T00:00:00Z',
    },
    files: [],
    manifest: [],
} satisfies ReleaseDetail;

const hit = {
    provider: 'anilist',
    provider_id: '16498',
    reference: 'anilist:16498',
    kind: 'anime',
    format: 'tv',
    titles: ['Attack on Titan'],
    airing: false,
} satisfies SearchView['hits'][number];

function newClient(): QueryClient {
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    vi.spyOn(client, 'invalidateQueries').mockResolvedValue(undefined);
    return client;
}

beforeEach(() => {
    vi.clearAllMocks();
});

describe('acceptCandidate', () => {
    it('sends the candidate index and the forced season and offset', async () => {
        vi.mocked(acceptMatch).mockResolvedValue({ data: detail } as never);
        const client = newClient();

        const result = await acceptCandidate(client, 10, 1, { season: 2, offset: 3 });

        expect(result).toEqual(detail);
        expect(acceptMatch).toHaveBeenCalledWith({
            path: { id: 10 },
            body: { candidate: 1, season: 2, offset: 3 },
        });
        expect(client.invalidateQueries).toHaveBeenCalledWith({ queryKey: ['review'] });
        expect(client.invalidateQueries).toHaveBeenCalledWith({ queryKey: ['releases'] });
        expect(client.invalidateQueries).toHaveBeenCalledWith({ queryKey: ['stats'] });
        expect(client.invalidateQueries).toHaveBeenCalledTimes(6);
    });

    it('leaves the fields out when the card did not set them', async () => {
        vi.mocked(acceptMatch).mockResolvedValue({ data: detail } as never);

        await acceptCandidate(newClient(), 10, 0);

        expect(acceptMatch).toHaveBeenCalledWith({
            path: { id: 10 },
            body: { candidate: 0 },
        });
    });
});

describe('pinReference', () => {
    it('sends the reference with the fields the card chose', async () => {
        vi.mocked(acceptMatch).mockResolvedValue({ data: detail } as never);

        await pinReference(newClient(), 10, 'anilist:16498', {
            kind: 'anime',
            season: 2,
            offset: 1,
        });

        expect(acceptMatch).toHaveBeenCalledWith({
            path: { id: 10 },
            body: { ref: 'anilist:16498', kind: 'anime', season: 2, offset: 1 },
        });
    });
});

describe('saveOverrides', () => {
    it('stores the rule and returns it', async () => {
        const stored = {
            key: 'Anime/Show',
            payload: { ignore: true },
            updated_at: '2026-01-01T00:00:00Z',
        };
        vi.mocked(writeOverride).mockResolvedValue({ data: stored } as never);

        const result = await saveOverrides(newClient(), 10, { ignore: true });

        expect(result).toEqual(stored);
        expect(writeOverride).toHaveBeenCalledWith({ path: { id: 10 }, body: { ignore: true } });
    });
});

describe('searchProvider', () => {
    it('passes the provider, query and year and returns the hits', async () => {
        const answer = { provider: 'anilist', query: 'Attack on Titan', hits: [hit] };
        vi.mocked(search).mockResolvedValue({ data: answer } as never);

        const result = await searchProvider('anilist', 'Attack on Titan', 2013);

        expect(result).toEqual(answer);
        expect(search).toHaveBeenCalledWith({
            path: { provider: 'anilist' },
            query: { q: 'Attack on Titan', year: 2013 },
        });
    });
});

describe('failed requests', () => {
    it('surfaces the problem detail and the status', async () => {
        vi.mocked(acceptMatch).mockResolvedValue({
            data: undefined,
            error: { detail: 'no candidate 4', status: 404 },
            response: { status: 404 } as Response,
        } as never);

        const failure = acceptCandidate(newClient(), 10, 4);

        await expect(failure).rejects.toBeInstanceOf(ApiError);
        await expect(failure).rejects.toMatchObject({
            message: 'no candidate 4',
            status: 404,
        });
    });

    it('reports an unreachable server without a status', async () => {
        vi.mocked(writeOverride).mockResolvedValue({
            data: undefined,
            error: new TypeError('fetch failed'),
        } as never);

        const failure = saveOverrides(newClient(), 10, { ignore: true });

        await expect(failure).rejects.toMatchObject({
            message: 'Saving the override failed: the server could not be reached.',
        });
    });
});
