import { describe, expect, it } from 'vitest';
import type { OperationView, PlanSummary, PlanView } from '@/api/generated';
import {
    actionLabel,
    filterOperations,
    formatBytes,
    operationGroups,
    planChanged,
    summaryRows,
} from './plan';

function operation(action: string, path: string): OperationView {
    return { action, path, kind: 'symlink' };
}

const summary: PlanSummary = {
    releases: 3,
    create: 4,
    retarget: 1,
    remove: 2,
    conflicts: 1,
    skipped: 0,
    duplicates: 2,
    fonts_linked: 5,
    fonts_skipped: 1,
    font_issues: 0,
    fonts_bytes: 2048,
};

describe('operationGroups', () => {
    it('groups in the reconcile order and keeps unknown actions after them', () => {
        const groups = operationGroups([
            operation('remove', 'c'),
            operation('create', 'a'),
            operation('rename', 'd'),
            operation('create', 'b'),
        ]);

        expect(groups.map((group) => group.action)).toEqual(['create', 'remove', 'rename']);
        expect(groups[0]?.operations.map((entry) => entry.path)).toEqual(['a', 'b']);
        expect(groups[2]?.label).toBe('rename');
    });

    it('has no groups for an empty plan', () => {
        expect(operationGroups([])).toEqual([]);
    });
});

describe('filterOperations', () => {
    it('keeps one action or every action for a blank value', () => {
        const operations = [operation('create', 'a'), operation('remove', 'b')];

        expect(filterOperations(operations, 'remove').map((entry) => entry.path)).toEqual(['b']);
        expect(filterOperations(operations, '')).toHaveLength(2);
    });
});

describe('actionLabel', () => {
    it('title-cases the three actions and keeps anything else', () => {
        expect(actionLabel('retarget')).toBe('Retarget');
        expect(actionLabel('prune')).toBe('prune');
    });
});

describe('summaryRows', () => {
    it('lists every count and formats the font bytes', () => {
        const rows = summaryRows(summary);

        expect(rows).toContainEqual({ label: 'Releases', value: '3' });
        expect(rows).toContainEqual({ label: 'Fonts linked', value: '5 (2.0 KiB)' });
        expect(rows).toContainEqual({ label: 'Font issues', value: '0' });
    });
});

describe('formatBytes', () => {
    it('uses binary units, one decimal above a byte size', () => {
        expect(formatBytes(0)).toBe('0 B');
        expect(formatBytes(-1)).toBe('0 B');
        expect(formatBytes(512)).toBe('512 B');
        expect(formatBytes(1536)).toBe('1.5 KiB');
        expect(formatBytes(1024 * 1024 * 3)).toBe('3.0 MiB');
    });
});

describe('planChanged', () => {
    it('is true for operations and for conflicts alone', () => {
        const plan: PlanView = { operations: [], conflicts: [], summary, skipped: [] };
        expect(planChanged(plan)).toBe(false);
        plan.conflicts.push({ path: 'x', reason: 'foreign' });
        expect(planChanged(plan)).toBe(true);
    });

    it('is true for skipped releases alone, with no operation or conflict', () => {
        const plan: PlanView = {
            operations: [],
            conflicts: [],
            summary,
            skipped: [{ release_id: 1, rel_path: 'Anime/Show', reason: 'no match' }],
        };

        expect(planChanged(plan)).toBe(true);
    });
});
