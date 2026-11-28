import { describe, expect, it } from 'vitest';
import {
    configEmpty,
    flattenConfig,
    formatConfigValue,
    OVERRIDES_FILE_NAME,
    parseOverrideRules,
} from './settings';

describe('flattenConfig', () => {
    it('turns nested tables into dotted rows and keeps their order', () => {
        const rows = flattenConfig({
            output: '/library',
            web: { user_header: 'x-auth-request-user', port: 8790 },
            naming: { movie_folder: '{title} ({year})' },
        });

        expect(rows).toEqual([
            { path: 'output', value: '/library' },
            { path: 'web.user_header', value: 'x-auth-request-user' },
            { path: 'web.port', value: '8790' },
            { path: 'naming.movie_folder', value: '{title} ({year})' },
        ]);
    });

    it('joins a list of scalars and leaves an empty table visible', () => {
        const rows = flattenConfig({
            sources: [
                { path: '/a', kind_hint: 'anime' },
                { path: '/b', kind_hint: 'auto' },
            ],
            langs: ['rus', 'eng'],
            http: {},
            empty: null,
            flag: true,
        });

        expect(rows).toContainEqual({ path: 'sources[0].path', value: '/a' });
        expect(rows).toContainEqual({ path: 'langs', value: 'rus, eng' });
        expect(rows).toContainEqual({ path: 'http', value: '(empty)' });
        expect(rows).toContainEqual({ path: 'empty', value: 'none' });
        expect(rows).toContainEqual({ path: 'flag', value: 'true' });
    });

    it('caps the depth instead of recursing forever', () => {
        let deep: unknown = 1;
        for (let index = 0; index < 15; index += 1) {
            deep = { [`level${index}`]: deep };
        }
        const rows = flattenConfig(deep);
        expect(rows.some((row) => row.value === '(too deep)')).toBe(true);
    });
});

describe('formatConfigValue', () => {
    it('formats each scalar shape', () => {
        expect(formatConfigValue('')).toBe('(empty)');
        expect(formatConfigValue(3)).toBe('3');
        expect(formatConfigValue(false)).toBe('false');
        expect(formatConfigValue([])).toBe('(empty)');
        expect(formatConfigValue({ a: 1 })).toBe('(table)');
    });
});

describe('configEmpty', () => {
    it('is true only for an empty object', () => {
        expect(configEmpty({})).toBe(true);
        expect(configEmpty({ a: 1 })).toBe(false);
        expect(configEmpty([])).toBe(false);
    });
});

describe('parseOverrideRules', () => {
    it('reads the exported array', () => {
        const rules = parseOverrideRules(
            JSON.stringify([{ key: 'Anime/A', payload: { prefer: true } }]),
        );
        expect(rules).toEqual([{ key: 'Anime/A', payload: { prefer: true } }]);
    });

    it('refuses text that is not JSON or not an array', () => {
        expect(() => parseOverrideRules('{')).toThrow('not valid JSON');
        expect(() => parseOverrideRules('{}')).toThrow('array of override rules');
    });

    it('refuses a rule without a key or a payload object', () => {
        expect(() => parseOverrideRules('[1]')).toThrow('not an object');
        expect(() => parseOverrideRules('[{"payload":{}}]')).toThrow('has no key');
        expect(() => parseOverrideRules('[{"key":"a","payload":1}]')).toThrow(
            'has no payload object',
        );
    });

    it('names the file the export uses', () => {
        expect(OVERRIDES_FILE_NAME.endsWith('.json')).toBe(true);
    });
});
