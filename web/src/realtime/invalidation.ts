// The engine's dotted event kinds and the vue-query caches each kind makes
// stale. GET /api/events names every frame after its kind, so the event name
// alone decides what to reload; the payload is only needed by the Activity
// page.
import type { QueryKey } from '@tanstack/vue-query';
import { queryKeys } from '@/api/queries';

/** Every kind the engine emits, as `EventKind::as_str` spells it. */
export const EVENT_KINDS = [
    'release.scanned',
    'release.matched',
    'release.review',
    'release.ignored',
    'release.empty',
    'release.skipped',
    'release.linked',
    'release.failed',
    'sync.applied',
    'watch.rescan',
    'release.rescan',
    'release.rematch',
    'override.written',
    'cleanup.trashed',
    'cleanup.restored',
    'cleanup.purged',
] as const;

const ACTIVITY_KEYS: readonly QueryKey[] = [queryKeys.activity, queryKeys.stats];

const RELEASE_KEYS: readonly QueryKey[] = [
    queryKeys.releases,
    queryKeys.review,
    queryKeys.problems,
    queryKeys.plan,
    ...ACTIVITY_KEYS,
];

const SYNC_KEYS: readonly QueryKey[] = [
    queryKeys.library,
    queryKeys.plan,
    queryKeys.problems,
    ...ACTIVITY_KEYS,
];

const OVERRIDE_KEYS: readonly QueryKey[] = [
    queryKeys.releases,
    queryKeys.review,
    queryKeys.overrides,
    queryKeys.problems,
    queryKeys.plan,
    queryKeys.library,
    ...ACTIVITY_KEYS,
];

// A rescan or an overflow can touch any release, so it reloads the same set a
// single release change does, plus the manifest-backed library view.
const WATCH_KEYS: readonly QueryKey[] = [...RELEASE_KEYS, queryKeys.library];

// A trashed folder leaves its source root: the page reloads the cleanup list
// and the trash at once, and the release-backed views follow the watcher's
// rescan.
const CLEANUP_KEYS: readonly QueryKey[] = [
    queryKeys.cleanup,
    queryKeys.trash,
    queryKeys.releases,
    queryKeys.review,
    queryKeys.problems,
    queryKeys.plan,
    queryKeys.library,
    ...ACTIVITY_KEYS,
];

const ALL_KEYS: readonly QueryKey[] = [
    queryKeys.stats,
    queryKeys.activity,
    queryKeys.releases,
    queryKeys.review,
    queryKeys.problems,
    queryKeys.library,
    queryKeys.plan,
    queryKeys.config,
    queryKeys.overrides,
    queryKeys.search,
    queryKeys.cleanup,
    queryKeys.trash,
];

/**
 * The cache prefixes one engine event invalidates.
 *
 * `lag` means the client missed frames, so every cache reloads. An unknown
 * kind still refreshes the activity history and the counters, which is safe
 * for a server newer than this build.
 */
export function invalidationKeys(kind: string): readonly QueryKey[] {
    if (kind === 'lag') {
        return ALL_KEYS;
    }
    switch (kind.split('.', 1)[0]) {
        case 'release':
            return RELEASE_KEYS;
        case 'sync':
            return SYNC_KEYS;
        case 'override':
            return OVERRIDE_KEYS;
        case 'watch':
            return WATCH_KEYS;
        case 'cleanup':
            return CLEANUP_KEYS;
        default:
            return ACTIVITY_KEYS;
    }
}
