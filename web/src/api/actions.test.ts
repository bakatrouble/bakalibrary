import { QueryClient } from '@tanstack/vue-query';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
    acceptMatch,
    apply,
    clearOverride,
    exportOverrides,
    importOverrides,
    purge,
    type ReleaseDetail,
    detail as releaseDetail,
    rematch,
    restore,
    type SearchView,
    search,
    type TrashView,
    trash,
    writeOverride,
} from '@/api/generated';
import {
    acceptCandidate,
    applyPlan,
    exportOverrideRules,
    importOverrideRules,
    pinReference,
    purgeTrashItem,
    rematchReleases,
    removeOverrides,
    restoreTrashItem,
    saveOverrides,
    searchProvider,
    switchInRelease,
    trashPaths,
} from './actions';
import { ApiError } from './queries';

vi.mock('@/api/generated', () => ({
    acceptMatch: vi.fn(),
    apply: vi.fn(),
    clearOverride: vi.fn(),
    cleanup: vi.fn(),
    rematch: vi.fn(),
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
        expect(client.invalidateQueries).toHaveBeenCalledWith({ queryKey: ['library'] });
        expect(client.invalidateQueries).toHaveBeenCalledTimes(7);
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

describe('rematchReleases', () => {
    it('posts the ids, refreshes the release caches and returns the run', async () => {
        const report = {
            releases: [{ release_id: 10, state: 'matched', files: 1, videos: 1 }],
            failures: [],
        };
        vi.mocked(rematch).mockResolvedValue({ data: report } as never);
        const client = newClient();

        const result = await rematchReleases(client, [10]);

        expect(result).toEqual(report);
        expect(rematch).toHaveBeenCalledWith({ body: { ids: [10] } });
        expect(client.invalidateQueries).toHaveBeenCalledWith({ queryKey: ['releases'] });
        expect(client.invalidateQueries).toHaveBeenCalledWith({ queryKey: ['problems'] });
    });
});

describe('removeOverrides', () => {
    it('clears the rule and returns whether one was removed', async () => {
        vi.mocked(clearOverride).mockResolvedValue({ data: { removed: true } } as never);
        const client = newClient();

        const result = await removeOverrides(client, 10);

        expect(result).toBe(true);
        expect(clearOverride).toHaveBeenCalledWith({ path: { id: 10 } });
        expect(client.invalidateQueries).toHaveBeenCalledWith({ queryKey: ['problems'] });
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

describe('applyPlan', () => {
    it('posts the apply and refreshes what a reconcile changes', async () => {
        const report = {
            sync: { written: 3, removed: 1, conflicts: 0, planned: 2, duplicates: 1 },
            skipped: [],
        };
        vi.mocked(apply).mockResolvedValue({ data: report } as never);
        const client = newClient();

        const result = await applyPlan(client);

        expect(result).toEqual(report);
        expect(apply).toHaveBeenCalledWith();
        expect(client.invalidateQueries).toHaveBeenCalledWith({ queryKey: ['library'] });
        expect(client.invalidateQueries).toHaveBeenCalledWith({ queryKey: ['plan'] });
        expect(client.invalidateQueries).toHaveBeenCalledTimes(7);
    });
});

describe('switchInRelease', () => {
    it('merges prefer into the rule the release already carries', async () => {
        vi.mocked(releaseDetail).mockResolvedValue({
            data: {
                ...detail,
                overrides: {
                    key: 'Anime/Show',
                    payload: {
                        ref: 'anilist:1',
                        kind: 'anime',
                        files: { 'Anime/Show/Show - 01.mkv': 's01e02' },
                    },
                    updated_at: '2026-01-01T00:00:00Z',
                },
            },
        } as never);
        vi.mocked(writeOverride).mockResolvedValue({
            data: {
                key: 'Anime/Show',
                payload: { prefer: true },
                updated_at: '2026-01-01T00:00:00Z',
            },
        } as never);

        await switchInRelease(newClient(), 10);

        expect(releaseDetail).toHaveBeenCalledWith({ path: { id: 10 } });
        expect(writeOverride).toHaveBeenCalledWith({
            path: { id: 10 },
            body: {
                ref: 'anilist:1',
                kind: 'anime',
                files: { 'Anime/Show/Show - 01.mkv': 's01e02' },
                prefer: true,
            },
        });
    });

    it('writes only prefer when the release has no rule yet', async () => {
        vi.mocked(releaseDetail).mockResolvedValue({ data: detail } as never);
        vi.mocked(writeOverride).mockResolvedValue({ data: {} } as never);

        await switchInRelease(newClient(), 10);

        expect(writeOverride).toHaveBeenCalledWith({ path: { id: 10 }, body: { prefer: true } });
    });

    it('clears prefer on the current winner before preferring the duplicate', async () => {
        // Regression: a second switch between the same two releases used to
        // leave both claims preferred, so the duplicate ranking fell through
        // to the source order and undid the switch (PLAN decision 3).
        vi.mocked(releaseDetail).mockImplementation((options) => {
            const id = (options as { path: { id: number } }).path.id;
            if (id === 20) {
                return Promise.resolve({
                    data: {
                        ...detail,
                        overrides: {
                            key: 'Anime/Winner',
                            payload: { ref: 'anilist:1', prefer: true },
                            updated_at: '2026-01-01T00:00:00Z',
                        },
                    },
                } as never);
            }
            return Promise.resolve({ data: detail } as never);
        });
        vi.mocked(writeOverride).mockResolvedValue({ data: {} } as never);

        await switchInRelease(newClient(), 10, 20);

        expect(writeOverride).toHaveBeenCalledWith({
            path: { id: 20 },
            body: { ref: 'anilist:1' },
        });
        expect(writeOverride).toHaveBeenCalledWith({ path: { id: 10 }, body: { prefer: true } });
        expect(writeOverride).toHaveBeenCalledTimes(2);
    });

    it('deletes the winner rule when prefer was its only field', async () => {
        // The common case: both releases had no rule until the first switch
        // set `prefer` alone. Clearing it would leave an empty payload, which
        // the server refuses to store, so the rule is removed outright.
        vi.mocked(releaseDetail).mockImplementation((options) => {
            const id = (options as { path: { id: number } }).path.id;
            if (id === 20) {
                return Promise.resolve({
                    data: {
                        ...detail,
                        overrides: {
                            key: 'Anime/Winner',
                            payload: { prefer: true },
                            updated_at: '2026-01-01T00:00:00Z',
                        },
                    },
                } as never);
            }
            return Promise.resolve({ data: detail } as never);
        });
        vi.mocked(clearOverride).mockResolvedValue({ data: { removed: true } } as never);
        vi.mocked(writeOverride).mockResolvedValue({ data: {} } as never);

        await switchInRelease(newClient(), 10, 20);

        expect(clearOverride).toHaveBeenCalledWith({ path: { id: 20 } });
        expect(writeOverride).toHaveBeenCalledWith({ path: { id: 10 }, body: { prefer: true } });
        expect(writeOverride).toHaveBeenCalledTimes(1);
    });

    it('does not touch the winner when it carries no prefer rule', async () => {
        vi.mocked(releaseDetail).mockResolvedValue({ data: detail } as never);
        vi.mocked(writeOverride).mockResolvedValue({ data: {} } as never);

        await switchInRelease(newClient(), 10, 20);

        expect(writeOverride).toHaveBeenCalledTimes(1);
        expect(writeOverride).toHaveBeenCalledWith({ path: { id: 10 }, body: { prefer: true } });
    });

    it('does not fetch a winner that is the release being switched in', async () => {
        vi.mocked(releaseDetail).mockResolvedValue({ data: detail } as never);
        vi.mocked(writeOverride).mockResolvedValue({ data: {} } as never);

        await switchInRelease(newClient(), 10, 10);

        expect(releaseDetail).toHaveBeenCalledTimes(1);
        expect(writeOverride).toHaveBeenCalledTimes(1);
    });
});

describe('override export and import', () => {
    it('returns the exported rules', async () => {
        const rules = [{ key: 'Anime/Show', payload: { prefer: true } }];
        vi.mocked(exportOverrides).mockResolvedValue({ data: rules } as never);

        await expect(exportOverrideRules()).resolves.toEqual(rules);
        expect(exportOverrides).toHaveBeenCalledWith();
    });

    it('imports the rules in one body and refreshes the caches', async () => {
        const rules = [{ key: 'Anime/Show', payload: { prefer: true } }];
        vi.mocked(importOverrides).mockResolvedValue({ data: { imported: 1 } } as never);
        const client = newClient();

        await expect(importOverrideRules(client, rules)).resolves.toBe(1);

        expect(importOverrides).toHaveBeenCalledWith({ body: { rules } });
        expect(client.invalidateQueries).toHaveBeenCalledWith({ queryKey: ['review'] });
        expect(client.invalidateQueries).toHaveBeenCalledTimes(7);
    });
});

describe('cleanup actions', () => {
    const item = {
        id: 3,
        root_id: 1,
        original_rel_path: 'Show',
        size: 10,
        file_count: 1,
        reason: 'sidecars_only',
        trashed_at: '2026-01-01T00:00:00Z',
        purge_after: '2026-01-31T00:00:00Z',
        state: 'trashed',
    };

    it('sends the selected rows with their fingerprints', async () => {
        const answer: TrashView = { items: [item], refused: [] };
        vi.mocked(trash).mockResolvedValue({ data: answer } as never);
        const client = newClient();
        const selected = [{ root_id: 1, rel_path: 'Show', fingerprint: 'blake3:abc' }];

        await expect(trashPaths(client, selected)).resolves.toEqual(answer);

        expect(trash).toHaveBeenCalledWith({ body: { items: selected } });
        expect(client.invalidateQueries).toHaveBeenCalledWith({ queryKey: ['cleanup'] });
        expect(client.invalidateQueries).toHaveBeenCalledWith({ queryKey: ['trash'] });
        expect(client.invalidateQueries).toHaveBeenCalledWith({ queryKey: ['library'] });
        expect(client.invalidateQueries).toHaveBeenCalledTimes(9);
    });

    it('restores and purges one id and refreshes the caches', async () => {
        vi.mocked(restore).mockResolvedValue({ data: { ...item, state: 'restored' } } as never);
        vi.mocked(purge).mockResolvedValue({ data: { ...item, state: 'purged' } } as never);
        const client = newClient();

        await expect(restoreTrashItem(client, 3)).resolves.toMatchObject({ state: 'restored' });
        await expect(purgeTrashItem(client, 3)).resolves.toMatchObject({ state: 'purged' });

        expect(restore).toHaveBeenCalledWith({ path: { id: 3 } });
        expect(purge).toHaveBeenCalledWith({ path: { id: 3 } });
        expect(client.invalidateQueries).toHaveBeenCalledWith({ queryKey: ['cleanup'] });
        expect(client.invalidateQueries).toHaveBeenCalledTimes(18);
    });
});
