// The Library page's pure helpers: the manifest paths as a tree Jellyfin would
// see, with the counts each item folder carries.

import type { LibraryEntryView, LibraryReleaseView } from '@/api/generated';

/** How many entries of each kind a node holds below itself. */
export interface LibraryCounts {
    episodes: number;
    nfo: number;
    images: number;
    folders: number;
}

/** One folder or file in the output tree. */
export interface LibraryNode {
    name: string;
    path: string;
    folder: boolean;
    /** The manifest kind (`dir`, `symlink`, `nfo` or `image`), when known. */
    kind?: string;
    /** The symlink target, for a linked video or sidecar. */
    target?: string;
    /** The release that owns the path. */
    releaseId?: number;
    children: LibraryNode[];
    counts: LibraryCounts;
}

function emptyCounts(): LibraryCounts {
    return { episodes: 0, nfo: 0, images: 0, folders: 0 };
}

/** Compare two paths so parents come before their children. */
function byPath(left: string, right: string): number {
    return left.localeCompare(right);
}

function childFolder(parent: LibraryNode, name: string, path: string): LibraryNode {
    const existing = parent.children.find((child) => child.folder && child.name === name);
    if (existing !== undefined) {
        return existing;
    }
    const node: LibraryNode = {
        name,
        path,
        folder: true,
        children: [],
        counts: emptyCounts(),
    };
    parent.children.push(node);
    return node;
}

/**
 * Build the output tree from the manifest paths.
 *
 * The paths are relative to the output root and already carry their library
 * folder as the first segment, so the roots are the four library folders. A
 * folder that has no `dir` row of its own still appears, because its children
 * name it.
 */
export function buildLibraryTree(entries: LibraryEntryView[]): LibraryNode[] {
    const roots: LibraryNode[] = [];
    const root: LibraryNode = {
        name: '',
        path: '',
        folder: true,
        children: roots,
        counts: emptyCounts(),
    };
    for (const entry of [...entries].sort((left, right) => byPath(left.path, right.path))) {
        const segments = entry.path.split('/').filter((segment) => segment.length > 0);
        if (segments.length === 0) {
            continue;
        }
        let parent = root;
        let path = '';
        for (const segment of segments.slice(0, -1)) {
            path = path.length === 0 ? segment : `${path}/${segment}`;
            parent = childFolder(parent, segment, path);
        }
        const name = segments.at(-1) ?? entry.path;
        path = path.length === 0 ? name : `${path}/${name}`;
        const existing = parent.children.find((child) => child.path === path);
        const node = existing ?? {
            name,
            path,
            folder: entry.kind === 'dir',
            children: [],
            counts: emptyCounts(),
        };
        node.folder = entry.kind === 'dir';
        node.kind = entry.kind;
        if (entry.target_or_hash !== undefined) {
            node.target = entry.target_or_hash;
        }
        if (entry.release_id !== undefined) {
            node.releaseId = entry.release_id;
        }
        if (existing === undefined) {
            parent.children.push(node);
        }
    }
    for (const node of roots) {
        node.counts = countNode(node);
    }
    return sortRoots(roots);
}

/** Count the leaves below a node and return the totals. */
function countNode(node: LibraryNode): LibraryCounts {
    const counts = emptyCounts();
    for (const child of node.children) {
        child.counts = countNode(child);
        counts.episodes += child.counts.episodes;
        counts.nfo += child.counts.nfo;
        counts.images += child.counts.images;
        counts.folders += child.counts.folders;
        if (child.folder) {
            counts.folders += 1;
        } else if (child.kind === 'symlink') {
            counts.episodes += 1;
        } else if (child.kind === 'nfo') {
            counts.nfo += 1;
        } else if (child.kind === 'image') {
            counts.images += 1;
        }
    }
    return counts;
}

/** The roots with the fallback-font folder last and the rest alphabetical. */
export function sortRoots(roots: LibraryNode[]): LibraryNode[] {
    return [...roots].sort((left, right) => {
        const leftFonts = left.name.startsWith('.');
        const rightFonts = right.name.startsWith('.');
        if (leftFonts !== rightFonts) {
            return leftFonts ? 1 : -1;
        }
        return left.name.localeCompare(right.name);
    });
}

/** A count with its noun in the right number. */
function counted(count: number, one: string, many: string): string {
    return `${count} ${count === 1 ? one : many}`;
}

/** A one-line summary of what a node holds. */
export function nodeSummary(node: LibraryNode): string {
    const parts: string[] = [];
    if (node.counts.episodes > 0) {
        parts.push(counted(node.counts.episodes, 'linked', 'linked'));
    }
    if (node.counts.nfo > 0) {
        parts.push(counted(node.counts.nfo, 'NFO', 'NFO'));
    }
    if (node.counts.images > 0) {
        parts.push(counted(node.counts.images, 'image', 'images'));
    }
    if (node.counts.folders > 0) {
        parts.push(counted(node.counts.folders, 'folder', 'folders'));
    }
    return parts.length === 0 ? 'empty' : parts.join(' · ');
}

/** Release id to release path, for the links beside an entry. */
export function releasePaths(releases: LibraryReleaseView[]): Map<number, string> {
    return new Map(releases.map((release) => [release.id, release.rel_path]));
}

/** The whole tree's totals. */
export function libraryTotals(tree: LibraryNode[]): LibraryCounts {
    const totals = emptyCounts();
    for (const node of tree) {
        totals.episodes += node.counts.episodes;
        totals.nfo += node.counts.nfo;
        totals.images += node.counts.images;
        totals.folders += node.counts.folders + 1;
    }
    return totals;
}

/** One title folder in the cover grid: a show or a movie. */
export interface CoverTitle {
    name: string;
    path: string;
    episodes: number;
    /** The manifest path of its poster, when the title folder holds one. */
    cover?: string;
    /** The release that owns the title folder's paths, when one does. */
    releaseId?: number;
}

/** One library folder and its titles, for the cover grid. */
export interface CoverLibrary {
    name: string;
    path: string;
    titles: CoverTitle[];
}

/** Every image path under a node, in tree order. */
function imagePaths(node: LibraryNode): string[] {
    const found: string[] = [];
    for (const child of node.children) {
        if (child.kind === 'image') {
            found.push(child.path);
        }
        found.push(...imagePaths(child));
    }
    return found;
}

/**
 * The poster a title folder shows: its `poster`, `folder` or `cover` image when
 * it has one, else its first image.
 */
function coverOf(node: LibraryNode): string | undefined {
    const images = imagePaths(node);
    const preferred = images.find((path) => /(?:^|\/)(?:poster|folder|cover)\.[a-z]+$/i.test(path));
    return preferred ?? images[0];
}

/** The first release id a node or any of its descendants names. */
function releaseOf(node: LibraryNode): number | undefined {
    if (node.releaseId !== undefined) {
        return node.releaseId;
    }
    for (const child of node.children) {
        const found = releaseOf(child);
        if (found !== undefined) {
            return found;
        }
    }
    return undefined;
}

/**
 * The cover grid's two levels: each library folder with its title folders.
 * Deeper folders (seasons, files) do not appear.
 */
export function coverLibraries(tree: LibraryNode[]): CoverLibrary[] {
    return tree
        .filter((library) => library.folder)
        .map((library) => ({
            name: library.name,
            path: library.path,
            titles: library.children
                .filter((title) => title.folder)
                .map((title) => ({
                    name: title.name,
                    path: title.path,
                    episodes: title.counts.episodes,
                    cover: coverOf(title),
                    releaseId: releaseOf(title),
                })),
        }));
}

/** The URL that serves one manifest image through the API. */
export function coverUrl(path: string): string {
    return `/api/library/image?path=${encodeURIComponent(path)}`;
}
