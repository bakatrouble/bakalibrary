// The override rule as the release and review pages edit it.
//
// The route replaces the whole payload, so every page edits a full draft: the
// fields a person changes plus the file and sidecar maps they did not touch.
// The stored `files` map holds `EpisodeKey` values, whose serde shape is an
// object; the request takes the `s01e02` text, so both are read here.

import type { OverrideRequest, OverrideView } from '@/api/generated';

/** The override rule as the page edits it. */
export interface OverrideDraft {
    ref?: string;
    kind?: string;
    season?: number;
    offset?: number;
    files: Record<string, string>;
    sidecars: Record<string, string>;
    ignore: boolean;
    prefer: boolean;
    keep: boolean;
}

/** The kind, season and offset a person edits on a card. */
export interface OverrideFields {
    kind?: string;
    season?: number;
    offset?: number;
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

function stringMap(value: unknown): Record<string, string> {
    if (!isRecord(value)) {
        return {};
    }
    const entries: [string, string][] = [];
    for (const [key, entry] of Object.entries(value)) {
        if (typeof entry === 'string') {
            entries.push([key, entry]);
        }
    }
    return Object.fromEntries(entries);
}

/** A non-negative whole number from stored JSON. */
function count(value: unknown): number | undefined {
    return typeof value === 'number' && Number.isInteger(value) && value >= 0 ? value : undefined;
}

/** One stored `EpisodeKey` as its text form, accepting either shape. */
function episodeKeyText(value: unknown): string | undefined {
    if (typeof value === 'string') {
        return episodeKey(value);
    }
    if (!isRecord(value)) {
        return undefined;
    }
    const season = count(value.season);
    const episode = count(value.episode);
    if (season === undefined || episode === undefined) {
        return undefined;
    }
    return `s${String(season).padStart(2, '0')}e${String(episode).padStart(2, '0')}`;
}

/** The stored `files` map, with object-shaped keys converted to text. */
function episodeKeyMap(value: unknown): Record<string, string> {
    if (!isRecord(value)) {
        return {};
    }
    const entries: [string, string][] = [];
    for (const [path, entry] of Object.entries(value)) {
        const key = episodeKeyText(entry);
        if (key !== undefined) {
            entries.push([path, key]);
        }
    }
    return Object.fromEntries(entries);
}

/** Read the effective rule a release detail or review item carries. */
export function overrideDraft(view: OverrideView | undefined): OverrideDraft {
    const draft: OverrideDraft = {
        files: {},
        sidecars: {},
        ignore: false,
        prefer: false,
        keep: false,
    };
    const payload = isRecord(view?.payload) ? view.payload : {};
    const ref = text(payload.ref);
    if (ref !== undefined) {
        draft.ref = ref;
    }
    const kind = text(payload.kind);
    if (kind !== undefined) {
        draft.kind = kind;
    }
    const season = number(payload.season);
    if (season !== undefined) {
        draft.season = season;
    }
    const offset = number(payload.offset);
    if (offset !== undefined) {
        draft.offset = offset;
    }
    draft.files = episodeKeyMap(payload.files);
    draft.sidecars = stringMap(payload.sidecars);
    draft.ignore = payload.ignore === true;
    draft.prefer = payload.prefer === true;
    draft.keep = payload.keep === true;
    return draft;
}

/**
 * A copy of the draft with its kind, season and offset replaced.
 *
 * The file and sidecar maps are copied untouched: the override route replaces
 * the whole rule, so dropping them would silently undo re-keyed episodes and
 * sidecar moves.
 */
export function withFields(draft: OverrideDraft, fields: OverrideFields): OverrideDraft {
    const next: OverrideDraft = {
        ...draft,
        files: { ...draft.files },
        sidecars: { ...draft.sidecars },
    };
    if (fields.kind !== undefined && fields.kind.length > 0) {
        next.kind = fields.kind;
    } else {
        delete next.kind;
    }
    if (fields.season !== undefined) {
        next.season = fields.season;
    } else {
        delete next.season;
    }
    if (fields.offset !== undefined) {
        next.offset = fields.offset;
    } else {
        delete next.offset;
    }
    return next;
}

/**
 * A copy of the draft that ignores the release.
 *
 * The reference, kind, season and offset are dropped: a rule with a `ref`
 * matches instead of ignoring. The file and sidecar maps stay, so lifting the
 * ignore later restores the re-keyed episodes and sidecar moves.
 */
export function ignoring(draft: OverrideDraft): OverrideDraft {
    const next: OverrideDraft = {
        ...draft,
        files: { ...draft.files },
        sidecars: { ...draft.sidecars },
        ignore: true,
        prefer: false,
        keep: false,
    };
    delete next.ref;
    delete next.kind;
    delete next.season;
    delete next.offset;
    return next;
}

/**
 * A copy of the draft that prefers this release over the duplicate winner.
 *
 * The reference, kind, season and offset stay: the release keeps its match and
 * only moves ahead of the other claimant. `ignore` is cleared because a rule
 * cannot both ignore and prefer, and the file and sidecar maps stay for the
 * same reason they do in every other edit.
 */
export function preferring(draft: OverrideDraft): OverrideDraft {
    return {
        ...draft,
        files: { ...draft.files },
        sidecars: { ...draft.sidecars },
        ignore: false,
        prefer: true,
    };
}

/**
 * A copy of the draft that no longer prefers this release.
 *
 * Switching another release in for the same slot must clear this one's
 * `prefer` too, or both claims stay preferred and the duplicate ranking
 * falls through to the source order instead of honouring the switch.
 */
export function unpreferring(draft: OverrideDraft): OverrideDraft {
    return {
        ...draft,
        files: { ...draft.files },
        sidecars: { ...draft.sidecars },
        prefer: false,
    };
}

/** A copy of the draft with one file's episode key replaced. */
export function withFileKey(draft: OverrideDraft, path: string, key: string): OverrideDraft {
    return { ...draft, files: { ...draft.files, [path]: key } };
}

/** A copy of the draft with one sidecar moved to another video. */
export function withSidecar(
    draft: OverrideDraft,
    sidecarPath: string,
    videoPath: string,
): OverrideDraft {
    return { ...draft, sidecars: { ...draft.sidecars, [sidecarPath]: videoPath } };
}

/** Validate and normalise an episode key (`s01e02`). */
export function episodeKey(value: string): string | undefined {
    const normalized = value.trim().toLowerCase();
    return /^s\d{1,3}e\d{1,4}$/.test(normalized) ? normalized : undefined;
}

/** The wire body for the draft, leaving out fields it does not set. */
export function overrideRequest(draft: OverrideDraft): OverrideRequest {
    const request: OverrideRequest = {};
    if (draft.ref !== undefined) {
        request.ref = draft.ref;
    }
    if (draft.kind !== undefined) {
        request.kind = draft.kind;
    }
    if (draft.season !== undefined) {
        request.season = draft.season;
    }
    if (draft.offset !== undefined) {
        request.offset = draft.offset;
    }
    if (Object.keys(draft.files).length > 0) {
        request.files = draft.files;
    }
    if (Object.keys(draft.sidecars).length > 0) {
        request.sidecars = draft.sidecars;
    }
    if (draft.ignore) {
        request.ignore = true;
    }
    if (draft.prefer) {
        request.prefer = true;
    }
    if (draft.keep) {
        request.keep = true;
    }
    return request;
}

/** True when the request sets no field the server accepts. */
export function isEmptyRequest(request: OverrideRequest): boolean {
    return (
        request.ref === undefined &&
        request.kind === undefined &&
        request.season === undefined &&
        request.offset === undefined &&
        request.files === undefined &&
        request.sidecars === undefined &&
        request.ignore !== true &&
        request.prefer !== true &&
        request.keep !== true
    );
}
