import { describe, expect, it } from 'vitest';
import type { LibraryEntryView } from '@/api/generated';
import {
    buildLibraryTree,
    coverLibraries,
    coverUrl,
    type LibraryNode,
    libraryTotals,
    nodeSummary,
    releasePaths,
    sortRoots,
} from './library';

function entry(
    path: string,
    kind: string,
    extra: Partial<LibraryEntryView> = {},
): LibraryEntryView {
    return { path, kind, ...extra };
}

const entries: LibraryEntryView[] = [
    entry('Shows', 'dir'),
    entry('Shows/Tremors (2020) [tmdbid-9362]', 'dir'),
    entry('Shows/Tremors (2020) [tmdbid-9362]/Season 1', 'dir'),
    entry('Shows/Tremors (2020) [tmdbid-9362]/Season 1/Tremors - S01E01.mkv', 'symlink', {
        target_or_hash: '/torrents/Tremors/e01.mkv',
        release_id: 11,
    }),
    entry('Shows/Tremors (2020) [tmdbid-9362]/Season 1/Tremors - S01E01.nfo', 'nfo', {
        target_or_hash: 'abc',
        release_id: 11,
    }),
    entry('Shows/Tremors (2020) [tmdbid-9362]/poster.jpg', 'image', {
        target_or_hash: 'def',
        release_id: 11,
    }),
    entry('.fonts', 'dir'),
    entry('.fonts/Some Font.ttf', 'symlink', { target_or_hash: '/torrents/A/font.ttf' }),
    entry('Anime (bakalibrary)', 'dir'),
];

function find(nodes: LibraryNode[], path: string): LibraryNode | undefined {
    for (const node of nodes) {
        if (node.path === path) {
            return node;
        }
        const found = find(node.children, path);
        if (found !== undefined) {
            return found;
        }
    }
    return undefined;
}

describe('buildLibraryTree', () => {
    const tree = buildLibraryTree(entries);

    it('puts the roots in order with the fallback fonts last', () => {
        expect(tree.map((root) => root.name)).toEqual(['Anime (bakalibrary)', 'Shows', '.fonts']);
    });

    it('nests the paths under their segments and keeps the leaf details', () => {
        const season = find(tree, 'Shows/Tremors (2020) [tmdbid-9362]/Season 1');
        expect(season?.folder).toBe(true);
        expect(season?.children).toHaveLength(2);

        const video = find(
            tree,
            'Shows/Tremors (2020) [tmdbid-9362]/Season 1/Tremors - S01E01.mkv',
        );
        expect(video?.folder).toBe(false);
        expect(video?.kind).toBe('symlink');
        expect(video?.target).toBe('/torrents/Tremors/e01.mkv');
        expect(video?.releaseId).toBe(11);
    });

    it('counts the leaves below every node', () => {
        const show = find(tree, 'Shows/Tremors (2020) [tmdbid-9362]');
        expect(show?.counts).toEqual({ episodes: 1, nfo: 1, images: 1, folders: 1 });
        expect(find(tree, 'Shows')?.counts.episodes).toBe(1);
    });

    it('creates a folder a child names even without its own dir row', () => {
        const tree = buildLibraryTree([entry('Movies/Film/Film.mkv', 'symlink')]);
        const film = find(tree, 'Movies/Film');
        expect(film?.folder).toBe(true);
        expect(film?.kind).toBeUndefined();
        expect(film?.counts.episodes).toBe(1);
    });

    it('ignores a path that names no segment', () => {
        expect(buildLibraryTree([entry('/', 'dir')])).toEqual([]);
    });
});

describe('nodeSummary', () => {
    it('joins the non-zero counts and says empty for nothing', () => {
        const tree = buildLibraryTree(entries);
        const show = find(tree, 'Shows/Tremors (2020) [tmdbid-9362]');
        expect(show === undefined ? '' : nodeSummary(show)).toBe(
            '1 linked · 1 NFO · 1 image · 1 folder',
        );
        expect(nodeSummary(buildLibraryTree([entry('Movies', 'dir')])[0] as LibraryNode)).toBe(
            'empty',
        );
    });
});

describe('libraryTotals', () => {
    it('adds the roots and their leaves', () => {
        const totals = libraryTotals(buildLibraryTree(entries));
        expect(totals).toEqual({ episodes: 2, nfo: 1, images: 1, folders: 5 });
    });
});

describe('releasePaths', () => {
    it('maps a release id to its path', () => {
        const paths = releasePaths([{ id: 4, rel_path: 'Anime/A', state: 'matched' }]);
        expect(paths.get(4)).toBe('Anime/A');
    });
});

describe('sortRoots', () => {
    it('keeps the dot folder last', () => {
        const roots = [
            { name: '.fonts' },
            { name: 'Shows' },
            { name: 'Anime' },
        ] as unknown as LibraryNode[];
        expect(sortRoots(roots).map((node) => node.name)).toEqual(['Anime', 'Shows', '.fonts']);
    });
});

describe('coverLibraries', () => {
    const entries: LibraryEntryView[] = [
        { path: 'Shows', kind: 'dir' },
        { path: 'Shows/Westworld', kind: 'dir' },
        { path: 'Shows/Westworld/Season 01', kind: 'dir' },
        {
            path: 'Shows/Westworld/Season 01/Westworld - 01.mkv',
            kind: 'symlink',
            target_or_hash: '/x',
        },
        { path: 'Shows/Westworld/Season 01/Westworld - 01.nfo', kind: 'nfo', target_or_hash: 'h1' },
        { path: 'Shows/Westworld/fanart.jpg', kind: 'image', target_or_hash: 'h2' },
        { path: 'Shows/Westworld/poster.jpg', kind: 'image', target_or_hash: 'h3' },
        { path: 'Movies', kind: 'dir' },
        { path: 'Movies/Tremors (1990) [tmdbid-9362]', kind: 'dir' },
        {
            path: 'Movies/Tremors (1990) [tmdbid-9362]/Tremors (1990).mkv',
            kind: 'symlink',
            target_or_hash: '/y',
        },
        {
            path: 'Movies/Tremors (1990) [tmdbid-9362]/backdrop.png',
            kind: 'image',
            target_or_hash: 'h4',
        },
    ];

    it('lists the library folders and their title folders, with the poster first', () => {
        const libraries = coverLibraries(buildLibraryTree(entries));
        const shows = libraries.find((library) => library.name === 'Shows');
        expect(shows?.titles.map((title) => title.name)).toEqual(['Westworld']);
        expect(shows?.titles[0].cover).toBe('Shows/Westworld/poster.jpg');
        expect(shows?.titles[0].episodes).toBe(1);
        expect(shows?.titles[0].releaseId).toBeUndefined();

        const movies = libraries.find((library) => library.name === 'Movies');
        expect(movies?.titles[0].cover).toBe('Movies/Tremors (1990) [tmdbid-9362]/backdrop.png');
    });

    it('builds an API URL that encodes the manifest path', () => {
        expect(coverUrl('Movies/Tremors (1990) [tmdbid-9362]/poster.png')).toBe(
            '/api/library/image?path=Movies%2FTremors%20(1990)%20%5Btmdbid-9362%5D%2Fposter.png',
        );
    });
});

describe('coverLibraries release link', () => {
    it('takes the release that owns the first path under the title folder', () => {
        const entries: LibraryEntryView[] = [
            { path: 'Movies', kind: 'dir' },
            { path: 'Movies/Film (2001)', kind: 'dir' },
            {
                path: 'Movies/Film (2001)/Film (2001).mkv',
                kind: 'symlink',
                target_or_hash: '/f',
                release_id: 42,
            },
        ];
        const movies = coverLibraries(buildLibraryTree(entries)).find(
            (library) => library.name === 'Movies',
        );
        expect(movies?.titles[0].releaseId).toBe(42);
    });
});
