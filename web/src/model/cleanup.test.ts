import { describe, expect, it } from 'vitest';
import type { CleanupRowView } from '@/api/generated';
import {
    canTrash,
    reasonLabel,
    roleSummary,
    rowKey,
    selectedRows,
    selectionSummary,
} from './cleanup';

function row(overrides: Partial<CleanupRowView> = {}): CleanupRowView {
    return {
        root_id: 1,
        root: '/data/media/Anime',
        rel_path: 'Bishounen Tanteidan',
        kind: 'folder',
        reason: 'sidecars_only',
        selectable: true,
        size: 1_024,
        file_count: 24,
        roles: { subtitle: 24 },
        last_changed: '2026-01-01T00:00:00Z',
        fingerprint: 'blake3:abc',
        files: [],
        ...overrides,
    };
}

describe('reasonLabel', () => {
    it('spells the store reasons as the plan writes them', () => {
        expect(reasonLabel('empty')).toBe('empty');
        expect(reasonLabel('sidecars_only')).toBe('sidecars only');
        expect(reasonLabel('ignored_files_only')).toBe('ignored files only');
        expect(reasonLabel('loose_sidecar')).toBe('loose sidecar');
    });

    it('keeps an unknown reason instead of hiding it', () => {
        expect(reasonLabel('something_new')).toBe('something_new');
    });
});

describe('roleSummary', () => {
    it('uses singular and plural labels in the role order', () => {
        expect(roleSummary({ subtitle: 24, audio: 1 })).toBe('24 subtitles · 1 audio track');
        expect(roleSummary({ font: 1 })).toBe('1 font');
    });

    it('leaves out a role with no file and falls back to the raw name', () => {
        expect(roleSummary({ video: 0, subtitle: 2 })).toBe('2 subtitles');
        expect(roleSummary({ playlist: 3 })).toBe('3 playlists');
    });

    it('is empty when there is no file', () => {
        expect(roleSummary({})).toBe('');
    });
});

describe('selection', () => {
    const first = row();
    const second = row({ rel_path: 'Welcome to the NHK', root_id: 2, size: 2_048, file_count: 24 });

    it('keys a row by root and path', () => {
        expect(rowKey(first)).toBe('1:Bishounen Tanteidan');
        expect(rowKey(second)).toBe('2:Welcome to the NHK');
    });

    it('returns the selected rows in list order', () => {
        const selected = new Set(['2:Welcome to the NHK']);

        expect(selectedRows([first, second], selected)).toEqual([second]);
        expect(selectedRows([first, second], new Set())).toEqual([]);
    });

    it('sums the selection for the confirmation', () => {
        expect(selectionSummary([first, second])).toEqual({
            count: 2,
            bytes: 3_072,
            files: 48,
            size: '3.0 KiB',
        });
        expect(selectionSummary([])).toEqual({ count: 0, bytes: 0, files: 0, size: '0 B' });
    });

    it('allows the trash only when the server allows it and something is chosen', () => {
        expect(canTrash(true, [first])).toBe(true);
        expect(canTrash(false, [first])).toBe(false);
        expect(canTrash(true, [])).toBe(false);
    });
});
