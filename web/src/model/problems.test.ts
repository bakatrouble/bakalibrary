import { describe, expect, it } from 'vitest';
import type { DuplicateView, EventView, ProblemsView } from '@/api/generated';
import {
    duplicateRows,
    failureDetail,
    failurePath,
    problemCounts,
    problemsEmpty,
    reasonLabel,
    slotText,
} from './problems';

const episodeSlot = {
    kind: 'episode',
    show: 'anilist:154587',
    key: { season: 1, episode: 2 },
};
const movieSlot = { kind: 'movie', provider: 'tmdb-movie:9362' };

function event(payload: Record<string, unknown>, releaseId?: number): EventView {
    return {
        id: 1,
        at: '2026-01-01T00:00:00Z',
        kind: 'release.failed',
        ...(releaseId === undefined ? {} : { release_id: releaseId }),
        payload,
    };
}

describe('slotText', () => {
    it('names a film by its provider ref', () => {
        expect(slotText(movieSlot)).toBe('Movie tmdb-movie:9362');
    });

    it('names an episode by its key and show', () => {
        expect(slotText(episodeSlot)).toBe('Episode s01e02 of anilist:154587');
    });

    it('degrades to JSON for an unknown shape', () => {
        expect(slotText({ kind: 'other' })).toBe('{"kind":"other"}');
        expect(slotText('plain')).toBe('plain');
    });

    it('copes with a missing ref or key', () => {
        expect(slotText({ kind: 'episode', show: 'anilist:1' })).toBe('Episode of anilist:1');
        expect(slotText({ kind: 'movie' })).toBe('Movie');
    });
});

describe('duplicateRows', () => {
    it('resolves both release paths to ids and keeps the slot text', () => {
        const duplicate: DuplicateView = {
            slot: episodeSlot,
            winner: 'Anime/A BDRip',
            duplicate: 'Anime/A WEB',
            reason: 'source',
        };
        const releases = [
            { id: 10, rel_path: 'Anime/A BDRip' },
            { id: 11, rel_path: 'Anime/A WEB' },
        ];

        expect(duplicateRows([duplicate], releases)).toEqual([
            {
                slot: 'Episode s01e02 of anilist:154587',
                winner: 'Anime/A BDRip',
                duplicate: 'Anime/A WEB',
                reason: 'source',
                winnerId: 10,
                duplicateId: 11,
            },
        ]);
    });

    it('leaves an id out when no release has the path', () => {
        const duplicate: DuplicateView = {
            slot: movieSlot,
            winner: 'A',
            duplicate: 'B',
            reason: 'tie',
        };

        const [row] = duplicateRows([duplicate], [{ id: 10, rel_path: 'A' }]);
        expect(row?.winnerId).toBe(10);
        expect(row?.duplicateId).toBeUndefined();
    });
});

describe('reasonLabel', () => {
    it('expands the source reason and keeps the rest', () => {
        expect(reasonLabel('source')).toBe('source rank');
        expect(reasonLabel('resolution')).toBe('resolution');
        expect(reasonLabel('weird')).toBe('weird');
    });
});

describe('failure events', () => {
    it('prefers the provider error and falls back to JSON', () => {
        expect(failureDetail(event({ error: 'HTTP 500 from TMDB' }))).toBe('HTTP 500 from TMDB');
        expect(failureDetail(event({ reason: 'timeout' }))).toBe('timeout');
        expect(failureDetail(event({ other: 1 }))).toBe('{"other":1}');
    });

    it('reads the release path when the payload carries one', () => {
        expect(failurePath(event({ rel_path: 'Anime/A' }))).toBe('Anime/A');
        expect(failurePath(event({ error: 'x' }))).toBeUndefined();
    });
});

describe('problemCounts', () => {
    const empty: ProblemsView = {
        orphans: [],
        duplicates: [],
        conflicts: [],
        skipped: [],
        failed_events: [],
    };

    it('counts every section', () => {
        const problems: ProblemsView = {
            ...empty,
            conflicts: [{ path: 'x', reason: 'foreign' }],
            failed_events: [event({ error: 'x' })],
        };

        expect(problemCounts(problems)).toEqual({
            failures: 1,
            duplicates: 0,
            conflicts: 1,
            skipped: 0,
            orphans: 0,
        });
    });

    it('is empty only when every section is', () => {
        expect(problemsEmpty(empty)).toBe(true);
        expect(
            problemsEmpty({ ...empty, skipped: [{ release_id: 1, rel_path: 'a', reason: 'b' }] }),
        ).toBe(false);
    });
});
