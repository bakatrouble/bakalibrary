import { describe, expect, it } from 'vitest';
import { queryKeys } from '@/api/queries';
import { EVENT_KINDS, invalidationKeys } from './invalidation';

describe('invalidationKeys', () => {
    it('refreshes the release, review and plan caches for a release event', () => {
        const keys = invalidationKeys('release.matched');

        expect(keys).toContainEqual(queryKeys.releases);
        expect(keys).toContainEqual(queryKeys.review);
        expect(keys).toContainEqual(queryKeys.problems);
        expect(keys).toContainEqual(queryKeys.plan);
        expect(keys).toContainEqual(queryKeys.stats);
        expect(keys).toContainEqual(queryKeys.activity);
    });

    it('refreshes the library and plan for a sync event', () => {
        const keys = invalidationKeys('sync.applied');

        expect(keys).toContainEqual(queryKeys.library);
        expect(keys).toContainEqual(queryKeys.plan);
        expect(keys).toContainEqual(queryKeys.stats);
    });

    it('refreshes the library for a watcher rescan', () => {
        const keys = invalidationKeys('watch.rescan');

        expect(keys).toContainEqual(queryKeys.library);
        expect(keys).toContainEqual(queryKeys.releases);
        expect(keys).toContainEqual(queryKeys.activity);
    });

    it('refreshes overrides and everything an override can move', () => {
        const keys = invalidationKeys('override.written');

        expect(keys).toContainEqual(queryKeys.overrides);
        expect(keys).toContainEqual(queryKeys.releases);
        expect(keys).toContainEqual(queryKeys.review);
        expect(keys).toContainEqual(queryKeys.library);
    });

    it('refreshes the cleanup, trash and library views for a cleanup event', () => {
        for (const kind of ['cleanup.trashed', 'cleanup.restored', 'cleanup.purged']) {
            const keys = invalidationKeys(kind);

            expect(keys).toContainEqual(queryKeys.cleanup);
            expect(keys).toContainEqual(queryKeys.trash);
            expect(keys).toContainEqual(queryKeys.library);
            expect(keys).toContainEqual(queryKeys.releases);
            expect(keys).toContainEqual(queryKeys.activity);
        }
    });

    it('reloads every cache after a lag frame', () => {
        const keys = invalidationKeys('lag');

        expect(keys).toHaveLength(12);
        expect(keys).toContainEqual(queryKeys.stats);
        expect(keys).toContainEqual(queryKeys.activity);
        expect(keys).toContainEqual(queryKeys.releases);
        expect(keys).toContainEqual(queryKeys.review);
        expect(keys).toContainEqual(queryKeys.problems);
        expect(keys).toContainEqual(queryKeys.library);
        expect(keys).toContainEqual(queryKeys.plan);
        expect(keys).toContainEqual(queryKeys.config);
        expect(keys).toContainEqual(queryKeys.overrides);
        expect(keys).toContainEqual(queryKeys.search);
        expect(keys).toContainEqual(queryKeys.cleanup);
        expect(keys).toContainEqual(queryKeys.trash);
    });

    it('keeps activity and counters fresh for an unknown kind', () => {
        const keys = invalidationKeys('provider.quota');

        expect(keys).toContainEqual(queryKeys.activity);
        expect(keys).toContainEqual(queryKeys.stats);
        expect(keys).not.toContainEqual(queryKeys.releases);
    });

    it('maps every engine kind to at least one cache', () => {
        for (const kind of EVENT_KINDS) {
            expect(invalidationKeys(kind).length).toBeGreaterThan(0);
        }
        expect(new Set(EVENT_KINDS).size).toBe(EVENT_KINDS.length);
    });
});
