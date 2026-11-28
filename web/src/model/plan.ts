// The Output preview page's pure helpers: how a plan groups its operations and
// how the counts above them read.

import type { OperationView, PlanSummary, PlanView } from '@/api/generated';

/** The actions the reconcile performs, in the order it lists them. */
export const OPERATION_ACTIONS = ['create', 'retarget', 'remove'] as const;

/** One action name. */
export type OperationAction = (typeof OPERATION_ACTIONS)[number];

const ACTION_LABELS: Record<string, string> = {
    create: 'Create',
    retarget: 'Retarget',
    remove: 'Remove',
};

/** One action's operations. */
export interface OperationGroup {
    action: string;
    label: string;
    operations: OperationView[];
}

/** A countable line above the list. */
export interface SummaryRow {
    label: string;
    value: string;
}

/** A readable label for an action; an unknown action keeps its own name. */
export function actionLabel(action: string): string {
    return ACTION_LABELS[action] ?? action;
}

/**
 * The operations grouped by action, in the plan's own order.
 *
 * An action the client does not know yet is still listed, after the known
 * ones, so a newer server does not hide work from this build.
 */
export function operationGroups(operations: OperationView[]): OperationGroup[] {
    const byAction = new Map<string, OperationView[]>();
    for (const operation of operations) {
        const list = byAction.get(operation.action) ?? [];
        list.push(operation);
        byAction.set(operation.action, list);
    }
    const known = OPERATION_ACTIONS.filter((action) => byAction.has(action));
    const extra = [...byAction.keys()]
        .filter((action) => !(OPERATION_ACTIONS as readonly string[]).includes(action))
        .sort();
    return [...known, ...extra].map((action) => ({
        action,
        label: actionLabel(action),
        operations: byAction.get(action) ?? [],
    }));
}

/** The operations of one action, or every operation for a blank action. */
export function filterOperations(operations: OperationView[], action: string): OperationView[] {
    return action.length === 0
        ? operations
        : operations.filter((operation) => operation.action === action);
}

/** The counts above a plan, as the page shows them. */
export function summaryRows(summary: PlanSummary): SummaryRow[] {
    const rows: SummaryRow[] = [
        { label: 'Releases', value: String(summary.releases) },
        { label: 'Create', value: String(summary.create) },
        { label: 'Retarget', value: String(summary.retarget) },
        { label: 'Remove', value: String(summary.remove) },
        { label: 'Conflicts', value: String(summary.conflicts) },
        { label: 'Skipped', value: String(summary.skipped) },
        { label: 'Duplicates', value: String(summary.duplicates) },
        {
            label: 'Fonts linked',
            value: `${summary.fonts_linked} (${formatBytes(summary.fonts_bytes)})`,
        },
        { label: 'Fonts skipped', value: String(summary.fonts_skipped) },
        { label: 'Font issues', value: String(summary.font_issues) },
    ];
    return rows;
}

/** Whether a plan would write, remove, refuse or skip anything. */
export function planChanged(plan: PlanView): boolean {
    return plan.operations.length > 0 || plan.conflicts.length > 0 || plan.skipped.length > 0;
}

/** A byte count with binary units and one decimal above a kibibyte. */
export function formatBytes(bytes: number): string {
    if (!Number.isFinite(bytes) || bytes <= 0) {
        return '0 B';
    }
    const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB'];
    let value = bytes;
    let unit = 0;
    while (value >= 1024 && unit < units.length - 1) {
        value /= 1024;
        unit += 1;
    }
    const rounded = unit === 0 ? String(Math.round(value)) : value.toFixed(1);
    return `${rounded} ${units[unit]}`;
}
