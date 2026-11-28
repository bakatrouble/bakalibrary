// The parser's stored output, narrowed from the JSON the API serves.
//
// `ReleaseSummary.parsed` and `FileView.parsed` are untyped in the generated
// client because the store keeps them as JSON. These readers check the shape
// once, so a page never indexes a value the server did not send.

/** An episode number with its fractional part in hundredths (`48.5`). */
export interface EpisodeNumber {
    whole: number;
    hundredths: number;
}

/** One parsed file name. */
export interface ParsedName {
    title?: string;
    episode_title?: string;
    episode?: EpisodeNumber;
    season?: number;
    year?: number;
    release_group?: string;
    release_version?: number;
    media_type?: string;
    source?: string;
    resolution?: string;
    kind?: string;
}

/** One title the matcher may search with. */
export interface ParsedTitle {
    text: string;
    normalized: string;
    source: string;
}

/** One parsed video of a release, keyed by its path inside the release. */
export interface ParsedFile {
    rel_path: string;
    name: ParsedName;
}

/** Everything the parser stored for a release. */
export interface ParsedRelease {
    rel_path?: string;
    folder_title?: string;
    titles: ParsedTitle[];
    season?: number;
    year?: number;
    source?: string;
    resolution?: string;
    kind?: string;
    first_episode?: EpisodeNumber;
    last_episode?: EpisodeNumber;
    files: ParsedFile[];
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function text(value: unknown): string | undefined {
    return typeof value === 'string' && value.length > 0 ? value : undefined;
}

function number(value: unknown): number | undefined {
    return typeof value === 'number' && Number.isFinite(value) ? value : undefined;
}

function readEpisodeNumber(value: unknown): EpisodeNumber | undefined {
    if (!isRecord(value)) {
        return undefined;
    }
    const whole = number(value.whole);
    const hundredths = number(value.hundredths);
    if (whole === undefined || hundredths === undefined) {
        return undefined;
    }
    return { whole, hundredths };
}

function readName(value: unknown): ParsedName {
    if (!isRecord(value)) {
        return {};
    }
    const name: ParsedName = {};
    const title = text(value.title);
    if (title !== undefined) {
        name.title = title;
    }
    const episodeTitle = text(value.episode_title);
    if (episodeTitle !== undefined) {
        name.episode_title = episodeTitle;
    }
    const episode = readEpisodeNumber(value.episode);
    if (episode !== undefined) {
        name.episode = episode;
    }
    const season = number(value.season);
    if (season !== undefined) {
        name.season = season;
    }
    const year = number(value.year);
    if (year !== undefined) {
        name.year = year;
    }
    const group = text(value.release_group);
    if (group !== undefined) {
        name.release_group = group;
    }
    const version = number(value.release_version);
    if (version !== undefined) {
        name.release_version = version;
    }
    const mediaType = text(value.media_type);
    if (mediaType !== undefined) {
        name.media_type = mediaType;
    }
    const source = text(value.source);
    if (source !== undefined) {
        name.source = source;
    }
    const resolution = text(value.resolution);
    if (resolution !== undefined) {
        name.resolution = resolution;
    }
    const kind = text(value.kind);
    if (kind !== undefined) {
        name.kind = kind;
    }
    return name;
}

function readTitles(value: unknown): ParsedTitle[] {
    if (!Array.isArray(value)) {
        return [];
    }
    const titles: ParsedTitle[] = [];
    for (const entry of value) {
        if (!isRecord(entry)) {
            continue;
        }
        const textValue = text(entry.text);
        if (textValue === undefined) {
            continue;
        }
        titles.push({
            text: textValue,
            normalized: text(entry.normalized) ?? textValue,
            source: text(entry.source) ?? 'unknown',
        });
    }
    return titles;
}

function readFiles(value: unknown): ParsedFile[] {
    if (!Array.isArray(value)) {
        return [];
    }
    const files: ParsedFile[] = [];
    for (const entry of value) {
        if (!isRecord(entry)) {
            continue;
        }
        const relPath = text(entry.rel_path);
        if (relPath === undefined) {
            continue;
        }
        files.push({ rel_path: relPath, name: readName(entry.name) });
    }
    return files;
}

/** Narrow one stored release parse. */
export function parsedRelease(value: unknown): ParsedRelease {
    if (!isRecord(value)) {
        return { titles: [], files: [] };
    }
    const parsed: ParsedRelease = {
        titles: readTitles(value.titles),
        files: readFiles(value.files),
    };
    const relPath = text(value.rel_path);
    if (relPath !== undefined) {
        parsed.rel_path = relPath;
    }
    const folderTitle = text(value.folder_title);
    if (folderTitle !== undefined) {
        parsed.folder_title = folderTitle;
    }
    const season = number(value.season);
    if (season !== undefined) {
        parsed.season = season;
    }
    const year = number(value.year);
    if (year !== undefined) {
        parsed.year = year;
    }
    const source = text(value.source);
    if (source !== undefined) {
        parsed.source = source;
    }
    const resolution = text(value.resolution);
    if (resolution !== undefined) {
        parsed.resolution = resolution;
    }
    const kind = text(value.kind);
    if (kind !== undefined) {
        parsed.kind = kind;
    }
    if (isRecord(value.episodes)) {
        parsed.first_episode = readEpisodeNumber(value.episodes.first);
        parsed.last_episode = readEpisodeNumber(value.episodes.last);
    }
    return parsed;
}

/** Narrow one stored file parse. */
export function parsedName(value: unknown): ParsedName {
    return readName(value);
}

/** An episode number as text, keeping `48.5` fractional. */
export function episodeNumberText(value: EpisodeNumber | undefined): string | undefined {
    if (value === undefined) {
        return undefined;
    }
    if (value.hundredths === 0) {
        return String(value.whole);
    }
    return `${value.whole}.${value.hundredths.toString().padStart(2, '0').replace(/0+$/, '')}`;
}

/** A release's episode span, as `01–12` or a single number. */
export function episodeRangeText(parsed: ParsedRelease): string | undefined {
    const first = episodeNumberText(parsed.first_episode);
    const last = episodeNumberText(parsed.last_episode);
    if (first === undefined && last === undefined) {
        return undefined;
    }
    if (first === last) {
        return first;
    }
    return [first ?? '?', last ?? '?'].join('–');
}

/** A file path relative to its release folder. */
export function relativeToRelease(releasePath: string, filePath: string): string {
    const prefix = `${releasePath.replace(/\/+$/, '')}/`;
    if (releasePath.length > 0 && filePath.startsWith(prefix)) {
        return filePath.slice(prefix.length);
    }
    return filePath;
}

/** The parsed name the release stored for a video, by its path. */
export function parsedVideo(parsed: ParsedRelease, videoPath: string): ParsedName | undefined {
    const relative = relativeToRelease(parsed.rel_path ?? '', videoPath);
    return parsed.files.find((file) => file.rel_path === relative)?.name;
}
