// One Server-Sent Events subscription for the whole app. The stream names
// every frame after its engine event kind; each kind invalidates the vue-query
// prefixes in ./invalidation. The browser reconnects on its own, so `error`
// only marks the stream as offline until the next `open`.
import { type QueryClient, useQueryClient } from '@tanstack/vue-query';
import { onScopeDispose, type Ref, ref } from 'vue';
import { EVENT_KINDS, invalidationKeys } from './invalidation';

/** The SSE endpoint. Relative, so it follows the page's origin. */
export const EVENTS_URL = '/api/events';

export type StreamStatus = 'connecting' | 'live' | 'offline';

export interface EngineEvents {
    /** Whether the stream is open, reconnecting or not started yet. */
    status: Ref<StreamStatus>;
}

/**
 * Subscribe to the engine stream and invalidate the caches its events stale.
 *
 * The default client is the app's query client; tests pass their own. The
 * subscription is closed with the owning effect scope.
 */
export function useEngineEvents(
    client: QueryClient = useQueryClient(),
    url: string = EVENTS_URL,
): EngineEvents {
    const status = ref<StreamStatus>('connecting');
    const source = new EventSource(url);

    const invalidate = (kind: string): void => {
        for (const queryKey of invalidationKeys(kind)) {
            void client.invalidateQueries({ queryKey });
        }
    };

    source.addEventListener('open', () => {
        status.value = 'live';
    });
    source.addEventListener('error', () => {
        status.value = 'offline';
    });
    for (const kind of EVENT_KINDS) {
        source.addEventListener(kind, () => invalidate(kind));
    }
    // A lag frame says the browser missed frames; reload everything.
    source.addEventListener('lag', () => invalidate('lag'));

    onScopeDispose(() => {
        source.close();
    });

    return { status };
}
