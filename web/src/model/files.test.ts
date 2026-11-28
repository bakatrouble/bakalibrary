import { describe, expect, it } from 'vitest';
import type { FileView } from '@/api/generated';
import { episodeMap, fileTree, previewEpisodeKey, sidecarRows } from './files';
import { parsedRelease } from './parsed';

function view(overrides: Partial<FileView> & Pick<FileView, 'id' | 'rel_path' | 'role'>): FileView {
    return {
        inode: 1,
        size: 10,
        mtime: '2026-01-01T00:00:00Z',
        parsed: {},
        ...overrides,
    };
}

const files: FileView[] = [
    view({ id: 1, rel_path: 'Show/S01E01.mkv', role: 'video' }),
    view({ id: 2, rel_path: 'Show/Subs/S01E01.rus.ass', role: 'subtitle', video_id: 1 }),
    view({ id: 3, rel_path: 'Show/S01E02.mkv', role: 'video' }),
    view({ id: 4, rel_path: 'Show/cover.jpg', role: 'image' }),
];

describe('fileTree', () => {
    it('renders directories before files, depth first', () => {
        const rows = fileTree(files);

        expect(rows.map((row) => [row.kind, row.path, row.depth])).toEqual([
            ['dir', 'Show', 0],
            ['dir', 'Show/Subs', 1],
            ['file', 'Show/Subs/S01E01.rus.ass', 2],
            ['file', 'Show/cover.jpg', 1],
            ['file', 'Show/S01E01.mkv', 1],
            ['file', 'Show/S01E02.mkv', 1],
        ]);
    });

    it('ignores paths that split into no segments', () => {
        const rows = fileTree([view({ id: 9, rel_path: '/', role: 'ignored' })]);

        expect(rows).toEqual([]);
    });
});

describe('previewEpisodeKey', () => {
    it('applies the offset to whole episodes', () => {
        expect(previewEpisodeKey({ episode: { whole: 3, hundredths: 0 } }, 2, 10)).toBe('s02e13');
        expect(previewEpisodeKey({ episode: { whole: 3, hundredths: 0 }, season: 4 }, 2, 0)).toBe(
            's04e03',
        );
    });

    it('marks fractions, episode zero and shifted non-positive numbers special', () => {
        expect(previewEpisodeKey({ episode: { whole: 48, hundredths: 50 } }, 1, 0)).toBe('special');
        expect(previewEpisodeKey({ episode: { whole: 0, hundredths: 0 } }, 1, 0)).toBe('special');
        expect(previewEpisodeKey({ episode: { whole: 1, hundredths: 0 } }, 1, -1)).toBe('special');
        expect(previewEpisodeKey({}, 1, 0)).toBe('special');
    });
});

describe('episodeMap', () => {
    const parsed = parsedRelease({
        season: 1,
        files: [
            { rel_path: 'S01E01.mkv', name: { episode: { whole: 1, hundredths: 0 } } },
            { rel_path: 'S01E02.mkv', name: { episode: { whole: 2, hundredths: 0 } } },
        ],
    });

    it('uses the stored key and previews the rest with the offset', () => {
        const stored: FileView = {
            ...view({
                id: 1,
                rel_path: 'Show/S01E01.mkv',
                role: 'video',
                parsed: { episode: { whole: 1, hundredths: 0 } },
            }),
            episode_key: 's00e05',
        };
        const rows = episodeMap(
            [stored, files[2]],
            parsedRelease({ ...parsed, rel_path: 'Show' }),
            10,
        );
        expect(rows[0].stored).toBe(true);
        expect(rows[0].libraryKey).toBe('s00e05');
        expect(rows[1].stored).toBe(false);
        expect(rows[1].libraryKey).toBe('s01e12');
    });

    it('skips files that are not videos', () => {
        const rows = episodeMap(files, parsed, 0);

        expect(rows).toHaveLength(2);
        expect(rows.map((row) => row.path)).toEqual(['Show/S01E01.mkv', 'Show/S01E02.mkv']);
    });
});

describe('sidecarRows', () => {
    it('follows the override before the scanned video id', () => {
        const rows = sidecarRows(files, { 'Show/Subs/S01E01.rus.ass': 'Show/S01E02.mkv' });

        expect(rows).toHaveLength(1);
        expect(rows[0].target?.rel_path).toBe('Show/S01E02.mkv');
        expect(rows[0].overridden).toBe(true);
    });

    it('falls back to video_id and leaves an orphan without a target', () => {
        const orphan = view({ id: 5, rel_path: 'Show/orphan.srt', role: 'subtitle' });

        const rows = sidecarRows([...files, orphan], {});

        expect(rows[0].target?.id).toBe(1);
        expect(rows[0].overridden).toBe(false);
        expect(rows[1].target).toBeUndefined();
    });
});
