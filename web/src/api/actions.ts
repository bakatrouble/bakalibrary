// The write actions the Review and Releases pages call. Each one goes through
// the generated client, unwraps the answer and refreshes the caches an engine
// action makes stale; pages never talk to the client directly.

import type { QueryClient } from '@tanstack/vue-query';
import {
    isEmptyRequest,
    overrideDraft,
    overrideRequest,
    preferring,
    unpreferring,
} from '@/model/overrides';
import {
    type ApplyResponse,
    acceptMatch,
    apply as applyRequest,
    clearOverride,
    exportOverrides as exportOverridesRequest,
    importOverrides as importOverridesRequest,
    type MatchRequest,
    type OverrideRequest,
    type OverrideRule,
    type OverrideView,
    purge as purgeRequest,
    type ReleaseDetail,
    type RescanResponse,
    detail as releaseDetail,
    rematch,
    restore as restoreRequest,
    type SearchView,
    search,
    type TrashItemView,
    type TrashRequestItem,
    type TrashView,
    trash as trashRequest,
    writeOverride,
} from './generated';
import { unwrap } from './queries';

/** Fields a person may force while accepting a reference. */
export interface MatchFields {
    kind?: string;
    season?: number;
    offset?: number;
}

/** The provider paths the manual search offers. */
export const SEARCH_PROVIDERS = ['anilist', 'tmdb-tv', 'tmdb-movie'] as const;

/** One provider path the manual search accepts. */
export type SearchProvider = (typeof SEARCH_PROVIDERS)[number];

/** Refresh everything a match, override or ignore can change. */
export async function refreshReleaseCaches(client: QueryClient): Promise<void> {
    await Promise.all(
        ['review', 'releases', 'plan', 'problems', 'library', 'stats', 'activity'].map((key) =>
            client.invalidateQueries({ queryKey: [key] }),
        ),
    );
}

/** Accept one index from the release's stored candidate list. */
export async function acceptCandidate(
    client: QueryClient,
    releaseId: number,
    candidate: number,
    fields: Pick<MatchFields, 'season' | 'offset'> = {},
): Promise<ReleaseDetail> {
    const body: MatchRequest = { candidate };
    if (fields.season !== undefined) {
        body.season = fields.season;
    }
    if (fields.offset !== undefined) {
        body.offset = fields.offset;
    }
    const detail = await unwrap(
        await acceptMatch({ path: { id: releaseId }, body }),
        'Accepting the candidate',
    );
    await refreshReleaseCaches(client);
    return detail;
}

/** Pin a release to a provider reference, from a search hit or by hand. */
export async function pinReference(
    client: QueryClient,
    releaseId: number,
    reference: string,
    fields: MatchFields = {},
): Promise<ReleaseDetail> {
    const body: MatchRequest = { ref: reference };
    if (fields.kind !== undefined) {
        body.kind = fields.kind;
    }
    if (fields.season !== undefined) {
        body.season = fields.season;
    }
    if (fields.offset !== undefined) {
        body.offset = fields.offset;
    }
    const detail = await unwrap(
        await acceptMatch({ path: { id: releaseId }, body }),
        'Pinning the reference',
    );
    await refreshReleaseCaches(client);
    return detail;
}

/** Store the typed override rule for one release. */
export async function saveOverrides(
    client: QueryClient,
    releaseId: number,
    body: OverrideRequest,
): Promise<OverrideView> {
    const stored = await unwrap(
        await writeOverride({ path: { id: releaseId }, body }),
        'Saving the override',
    );
    await refreshReleaseCaches(client);
    return stored;
}

/**
 * Remove the override rule for one release's path, if any.
 *
 * Every stored rule must set at least one field, so a rule that would be
 * left with nothing after an edit (lifting the last `prefer` or `keep`) is
 * removed outright rather than written back empty, which the server would
 * refuse.
 */
export async function removeOverrides(client: QueryClient, releaseId: number): Promise<boolean> {
    const result = await unwrap(
        await clearOverride({ path: { id: releaseId } }),
        'Clearing the override',
    );
    await refreshReleaseCaches(client);
    return result.removed;
}

/** Search one provider by title; the server applies its cache and budget. */
export async function searchProvider(
    provider: SearchProvider,
    title: string,
    year?: number,
): Promise<SearchView> {
    return unwrap(
        await search({ path: { provider }, query: { q: title, year } }),
        `Searching ${provider}`,
    );
}

/**
 * Clear each named release's stored match and match it again.
 *
 * A pinned override still wins on the pass. The caller shows the per-release
 * states the server answers with.
 */
export async function rematchReleases(
    client: QueryClient,
    ids: readonly number[],
): Promise<RescanResponse> {
    const report = await unwrap(
        await rematch({ body: { ids: [...ids] } }),
        'Clearing and matching again',
    );
    await refreshReleaseCaches(client);
    return report;
}

/** Re-plan the library and apply the plan, then refresh what it changed. */
export async function applyPlan(client: QueryClient): Promise<ApplyResponse> {
    const report = await unwrap(await applyRequest(), 'Applying the plan');
    await Promise.all(
        ['releases', 'review', 'plan', 'problems', 'library', 'stats', 'activity'].map((key) =>
            client.invalidateQueries({ queryKey: [key] }),
        ),
    );
    return report;
}

/**
 * Prefer one duplicate release over the winner.
 *
 * The write carries the release's effective rule, because the override route
 * replaces the whole payload; dropping a reference or a file key here would
 * un-match the release or lose a person's earlier edit. The engine compares
 * the write with that rule and keeps a preference-only change (this merge)
 * from un-matching the release, so Apply relinks the slot without a rescan.
 *
 * `winnerId` is the release the Problems page currently lists as linking the
 * slot. When it carries its own `prefer` rule from an earlier switch, that
 * rule is cleared first: the duplicate ranking breaks a tie between two
 * preferred claims by source order, so leaving the old one set would undo
 * this switch the moment both releases are preferred. Clearing `prefer`
 * removes the rule outright when it was the winner's only field, since the
 * server refuses to store a rule that sets nothing.
 */
export async function switchInRelease(
    client: QueryClient,
    releaseId: number,
    winnerId?: number,
): Promise<OverrideView> {
    if (winnerId !== undefined && winnerId !== releaseId) {
        const winner = await unwrap(
            await releaseDetail({ path: { id: winnerId } }),
            `Loading release ${winnerId}`,
        );
        const winnerDraft = overrideDraft(winner.overrides);
        if (winnerDraft.prefer) {
            const request = overrideRequest(unpreferring(winnerDraft));
            if (isEmptyRequest(request)) {
                await removeOverrides(client, winnerId);
            } else {
                await saveOverrides(client, winnerId, request);
            }
        }
    }
    const release = await unwrap(
        await releaseDetail({ path: { id: releaseId } }),
        `Loading release ${releaseId}`,
    );
    const request = overrideRequest(preferring(overrideDraft(release.overrides)));
    return saveOverrides(client, releaseId, request);
}

/** Download every stored override rule. */
export async function exportOverrideRules(): Promise<OverrideRule[]> {
    return unwrap(await exportOverridesRequest(), 'Exporting the overrides');
}

/** Merge rules from a file into the store, then refresh the caches. */
export async function importOverrideRules(
    client: QueryClient,
    rules: OverrideRule[],
): Promise<number> {
    const result = await unwrap(
        await importOverridesRequest({ body: { rules } }),
        'Importing the overrides',
    );
    await refreshReleaseCaches(client);
    return result.imported;
}

/**
 * Refresh everything a trash action can change.
 *
 * The folder leaves its source root, which the watcher turns into a release
 * rescan; refreshing the release-backed caches now means the page shows the
 * cleanup list and the trash immediately, and the watcher's event catches the
 * library up.
 */
async function refreshCleanupCaches(client: QueryClient): Promise<void> {
    await Promise.all(
        [
            'cleanup',
            'trash',
            'releases',
            'review',
            'plan',
            'problems',
            'library',
            'stats',
            'activity',
        ].map((key) => client.invalidateQueries({ queryKey: [key] })),
    );
}

/** Move the selected paths into the trash. */
export async function trashPaths(
    client: QueryClient,
    items: TrashRequestItem[],
): Promise<TrashView> {
    const result = await unwrap(
        await trashRequest({ body: { items } }),
        'Moving the paths to the trash',
    );
    await refreshCleanupCaches(client);
    return result;
}

/** Move one trashed path back to its original place. */
export async function restoreTrashItem(client: QueryClient, id: number): Promise<TrashItemView> {
    const result = await unwrap(
        await restoreRequest({ path: { id } }),
        'Restoring the trashed path',
    );
    await refreshCleanupCaches(client);
    return result;
}

/** Delete one trashed path for good. */
export async function purgeTrashItem(client: QueryClient, id: number): Promise<TrashItemView> {
    const result = await unwrap(await purgeRequest({ path: { id } }), 'Deleting the trashed path');
    await refreshCleanupCaches(client);
    return result;
}
