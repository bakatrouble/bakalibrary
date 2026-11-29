// The matcher's scored candidate list, narrowed from `match.candidates`.
//
// The score is title similarity plus four signed adjustments; the review card
// shows each part, so a person can see why a candidate is close even when the
// total is below the threshold.

/** The four signed adjustments on top of the title similarity. */
export interface ScoreAdjustment {
    year: number;
    format: number;
    episodes: number;
    season: number;
    subtitle: number;
    prefix: number;
}

/** One provider entry the matcher scored. */
export interface Candidate {
    provider: string;
    provider_id: string;
    kind: string;
    format: string;
    titles: string[];
    episodes?: number;
    year?: number;
    airing: boolean;
    season?: number;
}

/** A candidate with the numbers behind its place in the list. */
export interface ScoredCandidate {
    candidate: Candidate;
    similarity: number;
    adjustment: ScoreAdjustment;
    /** Clamped to [0, 1]; what is stored and shown as the score. */
    score: number;
    /** The sum before the clamp; the breakdown's total. */
    raw: number;
}

/** One row of a candidate's score breakdown. */
export interface ScorePart {
    label: string;
    value: number;
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function text(value: unknown): string | undefined {
    return typeof value === 'string' && value.length > 0 ? value : undefined;
}

function number(value: unknown): number | undefined {
    if (typeof value !== 'number' || !Number.isFinite(value)) {
        return undefined;
    }
    return value;
}

function readCandidate(value: unknown): Candidate | undefined {
    if (!isRecord(value)) {
        return undefined;
    }
    const provider = text(value.provider);
    const providerId = text(value.provider_id);
    if (provider === undefined || providerId === undefined) {
        return undefined;
    }
    const rawTitles = Array.isArray(value.titles) ? value.titles : [];
    const titles = rawTitles.filter((title): title is string => typeof title === 'string');
    const candidate: Candidate = {
        provider,
        provider_id: providerId,
        kind: text(value.kind) ?? 'anime',
        format: text(value.format) ?? 'other',
        titles,
        airing: value.airing === true,
    };
    const episodes = number(value.episodes);
    if (episodes !== undefined) {
        candidate.episodes = episodes;
    }
    const year = number(value.year);
    if (year !== undefined) {
        candidate.year = year;
    }
    const season = number(value.season);
    if (season !== undefined) {
        candidate.season = season;
    }
    return candidate;
}

function readAdjustment(value: unknown): ScoreAdjustment {
    const record = isRecord(value) ? value : {};
    return {
        year: number(record.year) ?? 0,
        format: number(record.format) ?? 0,
        episodes: number(record.episodes) ?? 0,
        season: number(record.season) ?? 0,
        subtitle: number(record.subtitle) ?? 0,
        prefix: number(record.prefix) ?? 0,
    };
}

/** The scored candidates a match row stored, best first. */
export function scoredCandidates(value: unknown): ScoredCandidate[] {
    if (!Array.isArray(value)) {
        return [];
    }
    const candidates: ScoredCandidate[] = [];
    for (const entry of value) {
        if (!isRecord(entry)) {
            continue;
        }
        const candidate = readCandidate(entry.candidate);
        if (candidate === undefined) {
            continue;
        }
        candidates.push({
            candidate,
            similarity: number(entry.similarity) ?? 0,
            adjustment: readAdjustment(entry.adjustment),
            score: number(entry.score) ?? 0,
            raw: number(entry.raw) ?? number(entry.score) ?? 0,
        });
    }
    return candidates;
}

/** The score parts of one candidate, similarity first and total last. */
export function scoreBreakdown(scored: ScoredCandidate): ScorePart[] {
    return [
        { label: 'Title', value: scored.similarity },
        { label: 'Year', value: scored.adjustment.year },
        { label: 'Format', value: scored.adjustment.format },
        { label: 'Episodes', value: scored.adjustment.episodes },
        { label: 'Season', value: scored.adjustment.season },
        { label: 'Subtitle', value: scored.adjustment.subtitle },
        { label: 'Prefix', value: scored.adjustment.prefix },
        { label: 'Total', value: scored.raw },
    ];
}

/** A signed score with three decimals, as the breakdown renders it. */
export function scoreText(value: number): string {
    if (value === 0) {
        return '0.000';
    }
    return `${value > 0 ? '+' : '−'}${Math.abs(value).toFixed(3)}`;
}

/** The primary title of a candidate, or its provider id. */
export function candidateTitle(candidate: Candidate): string {
    return candidate.titles[0] ?? `${candidate.provider}:${candidate.provider_id}`;
}

/** The secondary titles, without the primary one. */
export function candidateSynonyms(candidate: Candidate): string[] {
    return candidate.titles.slice(1);
}

/** A one-line description of the candidate's facts. */
export function candidateFacts(candidate: Candidate): string[] {
    const facts = [`Kind: ${candidate.kind}`, `Format: ${candidate.format}`];
    if (candidate.year !== undefined) {
        facts.push(`Year: ${candidate.year}`);
    }
    if (candidate.episodes !== undefined) {
        facts.push(`Episodes: ${candidate.episodes}`);
    }
    if (candidate.season !== undefined) {
        facts.push(`Season: ${candidate.season}`);
    }
    if (candidate.airing) {
        facts.push('Airing: yes');
    }
    return facts;
}

/**
 * The provider's own page for a title, or undefined when the provider or the
 * id is not one the site links. TMDB keeps films under `/movie/` and shows
 * under `/tv/`; AniList keeps every anime under `/anime/`.
 */
export function providerUrl(
    provider: string,
    providerId: string,
    kind: string,
): string | undefined {
    if (!/^\d+$/.test(providerId)) {
        return undefined;
    }
    if (provider === 'anilist') {
        return `https://anilist.co/anime/${providerId}`;
    }
    if (provider === 'tmdb') {
        const section = kind === 'show' ? 'tv' : 'movie';
        return `https://www.themoviedb.org/${section}/${providerId}`;
    }
    return undefined;
}

/**
 * The title a release's stored match resolves to: the candidate whose id is
 * the matched provider id, read the way the candidate card reads it. `undefined`
 * when the match carries no such candidate (a manual pin, for example).
 */
export function matchedTitle(
    match: { provider_id: string; candidates: unknown } | undefined | null,
): string | undefined {
    if (!match) {
        return undefined;
    }
    const found = scoredCandidates(match.candidates).find(
        (scored) => scored.candidate.provider_id === match.provider_id,
    );
    return found ? candidateTitle(found.candidate) : undefined;
}
