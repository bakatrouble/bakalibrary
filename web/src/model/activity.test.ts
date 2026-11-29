import { describe, expect, it } from 'vitest';
import type { EventView } from '@/api/generated';
import {
    ACTIVITY_LIMITS,
    activityQuery,
    eventActor,
    eventHeadline,
    kindGroup,
    kindLabel,
    prettyPayload,
} from './activity';

function event(payload: unknown): EventView {
    return { id: 1, at: '2026-01-01T00:00:00Z', kind: 'release.matched', payload };
}

describe('activityQuery', () => {
    it('always sends the limit and sorts the kinds', () => {
        expect(activityQuery({ limit: 100, kinds: [] })).toEqual({ limit: 100 });
        expect(activityQuery({ limit: 50, kinds: ['sync.applied', 'release.failed'] })).toEqual({
            limit: 50,
            kind: 'release.failed,sync.applied',
        });
    });

    it('sends the release id only when the page picked one', () => {
        expect(activityQuery({ limit: 50, releaseId: 7, kinds: [] })).toEqual({
            limit: 50,
            release_id: 7,
        });
    });

    it('sends the cursor only for a later page', () => {
        expect(activityQuery({ limit: 50, kinds: [], before: 120 })).toEqual({
            limit: 50,
            before: 120,
        });
    });

    it('offers page sizes the route accepts', () => {
        expect(ACTIVITY_LIMITS.every((limit) => limit > 0 && limit <= 500)).toBe(true);
    });
});

describe('eventHeadline', () => {
    it('takes the first useful field of the payload', () => {
        expect(eventHeadline(event({ rel_path: 'Anime/A', ref: 'anilist:1' }))).toBe('Anime/A');
        expect(eventHeadline(event({ ref: 'anilist:1' }))).toBe('anilist:1');
        expect(eventHeadline(event({ key: 'Anime/*' }))).toBe('Anime/*');
        expect(eventHeadline(event({ error: 'boom' }))).toBe('boom');
    });

    it('shows a count when that is all the payload has', () => {
        expect(eventHeadline(event({ imported: 4 }))).toBe('4');
        expect(eventHeadline(event({ written: 0 }))).toBe('0');
        expect(eventHeadline(event({}))).toBe('');
        expect(eventHeadline(event('text'))).toBe('');
    });
});

describe('eventActor', () => {
    it('reads a person action and ignores a pipeline event', () => {
        expect(eventActor(event({ actor: 'alice' }))).toBe('alice');
        expect(eventActor(event({}))).toBeUndefined();
    });
});

describe('prettyPayload', () => {
    it('indents JSON and survives a value JSON cannot print', () => {
        expect(prettyPayload({ a: 1 })).toBe('{\n  "a": 1\n}');
        const cycle: Record<string, unknown> = {};
        cycle.self = cycle;
        expect(prettyPayload(cycle)).toBe('[object Object]');
    });
});

describe('kind helpers', () => {
    it('groups on the prefix and labels with spaces', () => {
        expect(kindGroup('release.matched')).toBe('release');
        expect(kindGroup('lag')).toBe('lag');
        expect(kindLabel('release.matched')).toBe('release matched');
    });
});
