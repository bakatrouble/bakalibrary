import { describe, expect, it } from 'vitest';
import { formatInstant } from './instant';

describe('formatInstant', () => {
    it('formats an RFC 3339 instant and keeps unparseable text', () => {
        expect(formatInstant('2026-01-01T00:00:00Z')).not.toBe('2026-01-01T00:00:00Z');
        expect(formatInstant('not a date')).toBe('not a date');
        expect(formatInstant(undefined)).toBe('');
        expect(formatInstant('')).toBe('');
    });
});
