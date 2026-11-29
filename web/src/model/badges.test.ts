import { describe, expect, it } from 'vitest';
import { TYPE_COLORS, typeColor } from './badges';

describe('typeColor', () => {
    it('gives a type the same colour every time', () => {
        expect(typeColor('release')).toBe(typeColor('release'));
    });

    it('uses the fixed colours for the library kinds', () => {
        expect(typeColor('dir')).toBe('neutral');
        expect(typeColor('symlink')).toBe('primary');
        expect(typeColor('video')).toBe('primary');
    });

    it('draws unknown types from the palette', () => {
        for (const name of ['release', 'sync', 'cleanup', 'override', 'watch']) {
            expect(TYPE_COLORS).toContain(typeColor(name));
        }
    });
});
