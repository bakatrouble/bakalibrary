// The write actions the Review and Releases pages call. Each one goes through
// the generated client, unwraps the answer and refreshes the caches an engine
// action makes stale; pages never talk to the client directly.

import type { QueryClient } from '@tanstack/vue-query';
import {
    acceptMatch,
    type MatchRequest,
    type OverrideRequest,
    type OverrideView,
    type ReleaseDetail,
    type SearchView,
    search,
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
        ['review', 'releases', 'plan', 'problems', 'stats', 'activity'].map((key) =>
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
