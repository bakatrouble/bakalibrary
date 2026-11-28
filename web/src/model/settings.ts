// The Settings page's pure helpers: the redacted config as dotted key/value
// rows, without recursing forever on a hostile shape.

import type { OverrideRule } from '@/api/generated';

/** One scalar leaf of the configuration. */
export interface ConfigRow {
    path: string;
    value: string;
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** A scalar, an empty container or a compact list as text. */
export function formatConfigValue(value: unknown): string {
    if (value === null) {
        return 'none';
    }
    if (typeof value === 'string') {
        return value.length === 0 ? '(empty)' : value;
    }
    if (typeof value === 'number' || typeof value === 'boolean') {
        return String(value);
    }
    if (Array.isArray(value)) {
        if (value.length === 0) {
            return '(empty)';
        }
        return value.map((item) => formatConfigValue(item)).join(', ');
    }
    if (isRecord(value)) {
        return Object.keys(value).length === 0 ? '(empty)' : '(table)';
    }
    return String(value);
}

/**
 * Flatten the configuration into dotted rows.
 *
 * Objects are descended and arrays of scalars are joined on one row; an empty
 * object or array is a leaf of its own, so a table that is configured but
 * empty still shows. The recursion depth is capped so a cyclic or absurd
 * value cannot hang the page.
 */
export function flattenConfig(value: unknown, prefix = '', depth = 0): ConfigRow[] {
    if (depth > 12) {
        return [{ path: prefix.length === 0 ? '(root)' : prefix, value: '(too deep)' }];
    }
    if (isRecord(value)) {
        const entries = Object.entries(value).filter(([key]) => key.length > 0);
        if (entries.length === 0) {
            return [{ path: prefix.length === 0 ? '(root)' : prefix, value: '(empty)' }];
        }
        return entries.flatMap(([key, child]) => {
            const path = prefix.length === 0 ? key : `${prefix}.${key}`;
            return flattenConfig(child, path, depth + 1);
        });
    }
    if (Array.isArray(value)) {
        if (value.length === 0) {
            return [{ path: prefix.length === 0 ? '(root)' : prefix, value: '(empty)' }];
        }
        const scalars = value.every((item) => !isRecord(item) && !Array.isArray(item));
        if (scalars) {
            return [
                {
                    path: prefix.length === 0 ? '(root)' : prefix,
                    value: value.map((item) => formatConfigValue(item)).join(', '),
                },
            ];
        }
        return value.flatMap((item, index) =>
            flattenConfig(item, `${prefix}[${index}]`, depth + 1),
        );
    }
    return [{ path: prefix.length === 0 ? '(root)' : prefix, value: formatConfigValue(value) }];
}

/** Whether the config carries anything to show. */
export function configEmpty(value: unknown): boolean {
    return isRecord(value) && Object.keys(value).length === 0;
}

/** What a download of the overrides should be called. */
export const OVERRIDES_FILE_NAME = 'bakalibrary-overrides.json';

/**
 * Read an imported file into the rules the route takes.
 *
 * The export is a JSON array of `{key, payload}`; a hand-written file may use
 * the same wrappers as a full response, so a plain array is required.
 */
export function parseOverrideRules(text: string): OverrideRule[] {
    let parsed: unknown;
    try {
        parsed = JSON.parse(text);
    } catch {
        throw new Error('The file is not valid JSON.');
    }
    if (!Array.isArray(parsed)) {
        throw new Error('The file must hold an array of override rules.');
    }
    return parsed.map((item, index) => {
        if (!isRecord(item)) {
            throw new Error(`Rule ${index + 1} is not an object.`);
        }
        const key = item.key;
        if (typeof key !== 'string' || key.trim().length === 0) {
            throw new Error(`Rule ${index + 1} has no key.`);
        }
        if (!isRecord(item.payload)) {
            throw new Error(`Rule ${index + 1} has no payload object.`);
        }
        return { key, payload: item.payload };
    });
}
