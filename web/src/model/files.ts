// The file tree, the episode map and the sidecar targets the release page
// renders. Everything here is pure; the override payload lives in
// `model/overrides.ts`.

import type { FileView } from '@/api/generated';
import type { ParsedName, ParsedRelease } from './parsed';
import { episodeNumberText, parsedName, parsedVideo } from './parsed';

/** One row of the rendered file tree: a directory or a file. */
export interface TreeRow {
    kind: 'dir' | 'file';
    path: string;
    name: string;
    depth: number;
    file?: FileView;
}

/** One video's place in the episode map. */
export interface EpisodeRow {
    path: string;
    fileId: number;
    parsedSeason?: number;
    parsedEpisode?: string;
    /** `file.episode_key` when the store has one, else the offset preview. */
    libraryKey: string;
    /** True when the store stored the key; false means this is a preview. */
    stored: boolean;
    offset: number;
}

/** One sidecar with the video the overrides and scan say it belongs to. */
export interface SidecarRow {
    file: FileView;
    target?: FileView;
    overridden: boolean;
}

function splitPath(path: string): string[] {
    return path.split('/').filter((segment) => segment.length > 0);
}

/**
 * The release's files as a directory tree, depth first, directories first.
 *
 * Paths are relative to the source root, so the release folder is the first
 * row; the tree does not assume it is depth one.
 */
export function fileTree(files: FileView[]): TreeRow[] {
    interface Node {
        name: string;
        path: string;
        depth: number;
        file?: FileView;
        children: Map<string, Node>;
    }
    const root: Node = { name: '', path: '', depth: -1, children: new Map() };
    for (const file of files) {
        const segments = splitPath(file.rel_path);
        if (segments.length === 0) {
            continue;
        }
        let parent = root;
        let path = '';
        for (const [index, segment] of segments.entries()) {
            path = path.length === 0 ? segment : `${path}/${segment}`;
            const existing = parent.children.get(segment);
            if (existing !== undefined) {
                parent = existing;
                continue;
            }
            const node: Node = { name: segment, path, depth: index, children: new Map() };
            if (index === segments.length - 1) {
                node.file = file;
            }
            parent.children.set(segment, node);
            parent = node;
        }
    }
    const rows: TreeRow[] = [];
    const walk = (node: Node): void => {
        const children = [...node.children.values()].sort((left, right) => {
            const leftDir = left.file === undefined;
            const rightDir = right.file === undefined;
            if (leftDir !== rightDir) {
                return leftDir ? -1 : 1;
            }
            return left.name.localeCompare(right.name, undefined, { sensitivity: 'base' });
        });
        for (const child of children) {
            rows.push(
                child.file === undefined
                    ? { kind: 'dir', path: child.path, name: child.name, depth: child.depth }
                    : {
                          kind: 'file',
                          path: child.path,
                          name: child.name,
                          depth: child.depth,
                          file: child.file,
                      },
            );
            walk(child);
        }
    };
    walk(root);
    return rows;
}

/** The video a sidecar belongs to, by the scan's `video_id`. */
export function videoById(files: FileView[], id: number | undefined): FileView | undefined {
    if (id === undefined) {
        return undefined;
    }
    return files.find((file) => file.id === id);
}

/** A library episode key preview from a parsed name and the release offset. */
export function previewEpisodeKey(
    name: ParsedName,
    releaseSeason: number | undefined,
    offset: number,
): string {
    const episode = name.episode;
    if (episode === undefined || episode.whole === 0 || episode.hundredths !== 0) {
        return 'special';
    }
    const shifted = episode.whole + offset;
    if (shifted < 1) {
        return 'special';
    }
    const season = name.season ?? releaseSeason ?? 1;
    return `s${String(season).padStart(2, '0')}e${String(shifted).padStart(2, '0')}`;
}

/**
 * The release's videos with their parsed place and the key they link as.
 *
 * A file row's `episode_key` is the store's decision and wins; otherwise the
 * page shows the offset applied to the parsed number, marked as a preview by
 * the caller.
 */
export function episodeMap(
    files: FileView[],
    releaseParsed: ParsedRelease,
    offset: number,
): EpisodeRow[] {
    return files
        .filter((file) => file.role === 'video')
        .map((file) => {
            const stored = parsedName(file.parsed);
            const fallback = parsedVideo(releaseParsed, file.rel_path);
            const name = stored.episode === undefined && fallback !== undefined ? fallback : stored;
            const row: EpisodeRow = {
                path: file.rel_path,
                fileId: file.id,
                libraryKey:
                    file.episode_key ?? previewEpisodeKey(name, releaseParsed.season, offset),
                stored: file.episode_key !== undefined,
                offset,
            };
            const season = name.season ?? releaseParsed.season;
            if (season !== undefined) {
                row.parsedSeason = season;
            }
            const episode = episodeNumberText(name.episode);
            if (episode !== undefined) {
                row.parsedEpisode = episode;
            }
            return row;
        });
}

/** The subtitle and audio sidecars with their effective target video. */
export function sidecarRows(files: FileView[], sidecars: Record<string, string>): SidecarRow[] {
    return files
        .filter((file) => file.role === 'subtitle' || file.role === 'audio')
        .map((file) => {
            const override = sidecars[file.rel_path];
            const targetPath = override ?? videoById(files, file.video_id)?.rel_path;
            const target =
                targetPath === undefined
                    ? undefined
                    : files.find((entry) => entry.rel_path === targetPath);
            const row: SidecarRow = { file, overridden: override !== undefined };
            if (target !== undefined) {
                row.target = target;
            }
            return row;
        });
}
