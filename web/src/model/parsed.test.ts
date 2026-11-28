import { describe, expect, it } from 'vitest';
import {
    episodeNumberText,
    episodeRangeText,
    parsedName,
    parsedRelease,
    parsedVideo,
    relativeToRelease,
} from './parsed';

describe('parsedRelease', () => {
    it('reads the titles, season, range and parsed files', () => {
        const parsed = parsedRelease({
            rel_path: 'Anime/Show',
            folder_title: 'Show',
            titles: [
                { text: 'Show', normalized: 'show', source: 'folder' },
                { text: 'Other', normalized: 'other', source: 'invariant' },
            ],
            season: 2,
            year: 2020,
            source: 'BDrip',
            resolution: '1080p',
            kind: 'episode',
            episodes: { first: { whole: 1, hundredths: 0 }, last: { whole: 12, hundredths: 0 } },
            files: [{ rel_path: 'Show - 01.mkv', name: { episode: { whole: 1, hundredths: 0 } } }],
        });

        expect(parsed.folder_title).toBe('Show');
        expect(parsed.titles.map((title) => title.text)).toEqual(['Show', 'Other']);
        expect(parsed.season).toBe(2);
        expect(parsed.year).toBe(2020);
        expect(parsed.source).toBe('BDrip');
        expect(parsed.resolution).toBe('1080p');
        expect(parsed.kind).toBe('episode');
        expect(episodeRangeText(parsed)).toBe('1–12');
        expect(parsed.files).toHaveLength(1);
        expect(parsed.files[0].name.episode).toEqual({ whole: 1, hundredths: 0 });
    });

    it('returns an empty parse for a value that is not an object', () => {
        expect(parsedRelease(null)).toEqual({ titles: [], files: [] });
        expect(parsedRelease([])).toEqual({ titles: [], files: [] });
    });

    it('drops malformed titles, files and episode numbers', () => {
        const parsed = parsedRelease({
            titles: [{ text: '' }, { normalized: 'no text' }, { text: 'Kept' }],
            episodes: { first: { whole: '1' }, last: null },
            files: [{ name: {} }, { rel_path: 'a.mkv', name: { episode: { whole: 1 } } }],
        });

        expect(parsed.titles).toEqual([{ text: 'Kept', normalized: 'Kept', source: 'unknown' }]);
        expect(parsed.first_episode).toBeUndefined();
        expect(parsed.last_episode).toBeUndefined();
        expect(parsed.files).toHaveLength(1);
        expect(parsed.files[0].name.episode).toBeUndefined();
    });
});

describe('parsedName', () => {
    it('keeps the fields the release page shows', () => {
        const name = parsedName({
            title: 'Pilot',
            episode_title: 'Red Rum',
            season: 1,
            episode: { whole: 2, hundredths: 0 },
            release_group: 'Subs',
            release_version: 2,
            media_type: 'TV',
            source: 'WEB-DL',
            resolution: '720p',
            kind: 'episode',
        });

        expect(name).toEqual({
            title: 'Pilot',
            episode_title: 'Red Rum',
            season: 1,
            episode: { whole: 2, hundredths: 0 },
            release_group: 'Subs',
            release_version: 2,
            media_type: 'TV',
            source: 'WEB-DL',
            resolution: '720p',
            kind: 'episode',
        });
    });
});

describe('episodeNumberText', () => {
    it('renders whole and fractional numbers as the parser separates them', () => {
        expect(episodeNumberText(undefined)).toBeUndefined();
        expect(episodeNumberText({ whole: 48, hundredths: 0 })).toBe('48');
        expect(episodeNumberText({ whole: 48, hundredths: 50 })).toBe('48.5');
        expect(episodeNumberText({ whole: 7, hundredths: 25 })).toBe('7.25');
    });
});

describe('relativeToRelease', () => {
    it('strips the release folder and leaves other paths alone', () => {
        expect(relativeToRelease('Anime/Show', 'Anime/Show/S01E01.mkv')).toBe('S01E01.mkv');
        expect(relativeToRelease('Anime/Show/', 'Anime/Show/S01E01.mkv')).toBe('S01E01.mkv');
        expect(relativeToRelease('Anime/Show', 'Anime/Other/S01E01.mkv')).toBe(
            'Anime/Other/S01E01.mkv',
        );
        expect(relativeToRelease('', 'Show.mkv')).toBe('Show.mkv');
    });
});

describe('parsedVideo', () => {
    it('finds the parsed name of a video by its release-relative path', () => {
        const parsed = parsedRelease({
            rel_path: 'Movies/Film',
            files: [{ rel_path: 'Film.mkv', name: { title: 'Film' } }],
        });

        expect(parsedVideo(parsed, 'Movies/Film/Film.mkv')?.title).toBe('Film');
        expect(parsedVideo(parsed, 'Movies/Film/Other.mkv')).toBeUndefined();
    });
});
