import { describe, expect, it } from 'vitest';
import {
    candidateFacts,
    candidateSynonyms,
    candidateTitle,
    matchedTitle,
    providerUrl,
    scoreBreakdown,
    scoredCandidates,
    scoreText,
} from './candidates';

function stored() {
    return [
        {
            candidate: {
                provider: 'anilist',
                provider_id: '16498',
                kind: 'anime',
                format: 'tv',
                titles: ['Shingeki no Kyojin', 'Attack on Titan'],
                episodes: 25,
                year: 2013,
                airing: false,
                season: 1,
            },
            similarity: 0.92,
            adjustment: { year: 0.04, format: 0.03, episodes: 0, season: 0.05, subtitle: -0.03 },
            score: 1,
        },
        {
            candidate: {
                provider: 'anilist',
                provider_id: '1',
                kind: 'anime',
                format: 'movie',
                titles: [],
                airing: true,
            },
            similarity: 0.5,
            adjustment: { year: 0, format: -0.05, episodes: 0, season: 0, subtitle: 0 },
            score: 0.45,
        },
    ];
}

describe('scoredCandidates', () => {
    it('reads the stored scored list and drops entries without a candidate', () => {
        const candidates = scoredCandidates([
            ...stored(),
            { similarity: 1 },
            { candidate: { provider: 'tmdb' }, score: 1 },
        ]);

        expect(candidates).toHaveLength(2);
        expect(candidates[0].candidate.provider_id).toBe('16498');
        expect(candidates[0].score).toBe(1);
        expect(candidates[1].candidate.year).toBeUndefined();
        expect(candidates[1].candidate.airing).toBe(true);
    });

    it('returns nothing when the value is not a list', () => {
        expect(scoredCandidates(undefined)).toEqual([]);
        expect(scoredCandidates({ candidate: {} })).toEqual([]);
    });
});

describe('scoreBreakdown', () => {
    it('lists the similarity, the four adjustments and the total', () => {
        const [first] = scoredCandidates(stored());

        expect(scoreBreakdown(first)).toEqual([
            { label: 'Title', value: 0.92 },
            { label: 'Year', value: 0.04 },
            { label: 'Format', value: 0.03 },
            { label: 'Episodes', value: 0 },
            { label: 'Season', value: 0.05 },
            { label: 'Subtitle', value: -0.03 },
            { label: 'Prefix', value: 0 },
            { label: 'Total', value: 1 },
        ]);
    });

    it('formats signed scores and zero', () => {
        expect(scoreText(0)).toBe('0.000');
        expect(scoreText(0.5)).toBe('+0.500');
        expect(scoreText(-0.1)).toBe('−0.100');
    });
});

describe('candidate facts', () => {
    it('uses the primary title and the rest as synonyms', () => {
        const [first] = scoredCandidates(stored());

        expect(candidateTitle(first.candidate)).toBe('Shingeki no Kyojin');
        expect(candidateSynonyms(first.candidate)).toEqual(['Attack on Titan']);
        expect(candidateFacts(first.candidate)).toEqual([
            'Kind: anime',
            'Format: tv',
            'Year: 2013',
            'Episodes: 25',
            'Season: 1',
        ]);
    });

    it('falls back to the provider reference when no title exists', () => {
        const [, second] = scoredCandidates(stored());

        expect(candidateTitle(second.candidate)).toBe('anilist:1');
        expect(candidateFacts(second.candidate)).toEqual([
            'Kind: anime',
            'Format: movie',
            'Airing: yes',
        ]);
    });
});

describe('providerUrl', () => {
    it('links AniList anime by id', () => {
        expect(providerUrl('anilist', '16498', 'anime')).toBe('https://anilist.co/anime/16498');
    });

    it('links TMDB films and shows to their own sections', () => {
        expect(providerUrl('tmdb', '9362', 'movie')).toBe('https://www.themoviedb.org/movie/9362');
        expect(providerUrl('tmdb', '1396', 'show')).toBe('https://www.themoviedb.org/tv/1396');
    });

    it('returns nothing for an unknown provider or a non-numeric id', () => {
        expect(providerUrl('trakt', '828', 'movie')).toBeUndefined();
        expect(providerUrl('tmdb', '../etc', 'movie')).toBeUndefined();
    });
});

describe('scoreBreakdown total', () => {
    it('shows the unclamped sum, so a score above one is not capped in view', () => {
        const [first] = scoredCandidates([
            {
                ...stored()[0],
                similarity: 1,
                adjustment: {
                    year: 0,
                    format: 0.03,
                    episodes: 0,
                    season: 0.05,
                    subtitle: 0,
                    prefix: 0.03,
                },
                score: 1,
                raw: 1.11,
            },
        ]);

        const total = scoreBreakdown(first).find((part) => part.label === 'Total');
        expect(total?.value).toBeCloseTo(1.11, 9);
    });
});

describe('matchedTitle', () => {
    it('reads the title of the candidate the match names', () => {
        expect(matchedTitle({ provider_id: '16498', candidates: stored() })).toBe(
            candidateTitle(scoredCandidates(stored())[0].candidate),
        );
    });

    it('is undefined when no candidate has the matched id', () => {
        expect(matchedTitle({ provider_id: '999', candidates: stored() })).toBeUndefined();
        expect(matchedTitle(undefined)).toBeUndefined();
    });
});
