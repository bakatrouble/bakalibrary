import { describe, expect, it } from 'vitest';
import {
    episodeKey,
    ignoring,
    isEmptyRequest,
    type OverrideDraft,
    overrideDraft,
    overrideRequest,
    preferring,
    withFields,
    withFileKey,
    withSidecar,
} from './overrides';

describe('overrideDraft', () => {
    it('reads a stored rule and copies its maps', () => {
        const draft = overrideDraft({
            key: 'Show',
            payload: {
                ref: 'anilist:1',
                kind: 'anime',
                season: 2,
                offset: 5,
                files: { 'Show/S01E01.mkv': 's02e05' },
                sidecars: { 'Show/a.srt': 'Show/S01E02.mkv' },
                ignore: false,
                prefer: true,
                keep: false,
            },
            updated_at: '2026-01-01T00:00:00Z',
        });

        expect(draft).toEqual({
            ref: 'anilist:1',
            kind: 'anime',
            season: 2,
            offset: 5,
            files: { 'Show/S01E01.mkv': 's02e05' },
            sidecars: { 'Show/a.srt': 'Show/S01E02.mkv' },
            ignore: false,
            prefer: true,
            keep: false,
        });
    });

    it('returns empty maps without a rule', () => {
        expect(overrideDraft(undefined)).toEqual({
            files: {},
            sidecars: {},
            ignore: false,
            prefer: false,
            keep: false,
        });
    });
});

describe('draft edits', () => {
    const draft: OverrideDraft = {
        files: { a: 's01e01' },
        sidecars: { s: 'v1' },
        ignore: false,
        prefer: false,
        keep: false,
    };

    it('replaces one file key without touching the others', () => {
        const next = withFileKey(draft, 'b', 's01e02');

        expect(next.files).toEqual({ a: 's01e01', b: 's01e02' });
        expect(draft.files).toEqual({ a: 's01e01' });
    });

    it('moves one sidecar without touching the others', () => {
        const next = withSidecar(draft, 's', 'v2');

        expect(next.sidecars).toEqual({ s: 'v2' });
        expect(draft.sidecars).toEqual({ s: 'v1' });
    });
});

describe('stored payload round-trip', () => {
    it('reads EpisodeKey objects back as text keys', () => {
        const draft = overrideDraft({
            key: 'Show',
            payload: {
                files: {
                    'Show/S01E01.mkv': { season: 2, episode: 5 },
                    'Show/S01E02.mkv': 's03e07',
                },
            },
            updated_at: '2026-01-01T00:00:00Z',
        });

        expect(draft.files).toEqual({
            'Show/S01E01.mkv': 's02e05',
            'Show/S01E02.mkv': 's03e07',
        });
    });

    it('sends the file and sidecar maps back when one key changes', () => {
        const draft = overrideDraft({
            key: 'Show',
            payload: {
                files: { 'Show/S01E01.mkv': { season: 2, episode: 5 } },
                sidecars: { 'Show/a.srt': 'Show/S01E02.mkv' },
            },
            updated_at: '2026-01-01T00:00:00Z',
        });
        const next = withFileKey(draft, 'Show/S01E02.mkv', 's02e06');

        expect(overrideRequest(next)).toEqual({
            files: {
                'Show/S01E01.mkv': 's02e05',
                'Show/S01E02.mkv': 's02e06',
            },
            sidecars: { 'Show/a.srt': 'Show/S01E02.mkv' },
        });
    });
});

describe('review field merges', () => {
    const stored: OverrideDraft = {
        ref: 'anilist:1',
        kind: 'anime',
        season: 1,
        offset: 0,
        files: { 'Show/S01E01.mkv': 's02e05' },
        sidecars: { 'Show/a.srt': 'Show/S01E02.mkv' },
        ignore: false,
        prefer: false,
        keep: false,
    };

    it('keeps the file and sidecar maps when the fields change', () => {
        const next = withFields(stored, { kind: 'movie', season: 3 });

        expect(next).toMatchObject({
            ref: 'anilist:1',
            kind: 'movie',
            season: 3,
            files: { 'Show/S01E01.mkv': 's02e05' },
            sidecars: { 'Show/a.srt': 'Show/S01E02.mkv' },
        });
        expect(next.offset).toBeUndefined();
    });

    it('keeps the maps when ignoring but drops the reference fields', () => {
        const next = ignoring({ ...stored, prefer: true });

        expect(next.ignore).toBe(true);
        expect(next.ref).toBeUndefined();
        expect(next.kind).toBeUndefined();
        expect(next.season).toBeUndefined();
        expect(next.offset).toBeUndefined();
        expect(next.prefer).toBe(false);
        expect(next.files).toEqual({ 'Show/S01E01.mkv': 's02e05' });
        expect(next.sidecars).toEqual({ 'Show/a.srt': 'Show/S01E02.mkv' });
    });
});

describe('overrideRequest', () => {
    it('sends only the fields the draft sets', () => {
        const request = overrideRequest({
            files: {},
            sidecars: { s: 'v' },
            ignore: true,
            prefer: false,
            keep: false,
        });

        expect(request).toEqual({ sidecars: { s: 'v' }, ignore: true });
    });

    it('keeps zero offset and season', () => {
        const request = overrideRequest({
            season: 0,
            offset: 0,
            files: {},
            sidecars: {},
            ignore: false,
            prefer: false,
            keep: false,
        });

        expect(request).toEqual({ season: 0, offset: 0 });
    });

    it('detects a request that sets nothing', () => {
        expect(
            isEmptyRequest({
                files: undefined,
                sidecars: undefined,
                ignore: false,
                prefer: false,
                keep: false,
            }),
        ).toBe(true);
        expect(isEmptyRequest({ kind: 'movie' })).toBe(false);
    });
});

describe('episodeKey', () => {
    it('normalises and validates the s01e02 form', () => {
        expect(episodeKey(' S01E02 ')).toBe('s01e02');
        expect(episodeKey('s0e1')).toBe('s0e1');
        expect(episodeKey('01x02')).toBeUndefined();
        expect(episodeKey('')).toBeUndefined();
    });
});

describe('preferring', () => {
    it('sets prefer, clears ignore and keeps the match and the maps', () => {
        const draft: OverrideDraft = {
            ref: 'anilist:1',
            kind: 'anime',
            season: 2,
            offset: 3,
            files: { 'Show/S01E01.mkv': 's02e05' },
            sidecars: { 'Show/a.srt': 'Show/S01E02.mkv' },
            ignore: true,
            prefer: false,
            keep: false,
        };

        const next = preferring(draft);

        expect(next).toEqual({ ...draft, ignore: false, prefer: true });
        expect(next.files).not.toBe(draft.files);
        expect(next.sidecars).not.toBe(draft.sidecars);
        expect(overrideRequest(next)).toEqual({
            ref: 'anilist:1',
            kind: 'anime',
            season: 2,
            offset: 3,
            files: { 'Show/S01E01.mkv': 's02e05' },
            sidecars: { 'Show/a.srt': 'Show/S01E02.mkv' },
            prefer: true,
        });
    });
});
