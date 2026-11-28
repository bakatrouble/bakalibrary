import { QueryClient } from '@tanstack/vue-query';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { effectScope } from 'vue';
import { queryKeys } from '@/api/queries';
import { EVENT_KINDS } from './invalidation';
import { useEngineEvents } from './useEngineEvents';

type Listener = (event: Event) => void;

// The smallest EventSource the composable uses. Production code is never told
// about it: the class replaces the browser global for the duration of a test.
class FakeEventSource {
    static last: FakeEventSource | undefined;

    readonly listeners = new Map<string, Set<Listener>>();
    closed = false;

    constructor(readonly url: string) {
        FakeEventSource.last = this;
    }

    addEventListener(type: string, listener: Listener): void {
        const listeners = this.listeners.get(type) ?? new Set<Listener>();
        listeners.add(listener);
        this.listeners.set(type, listeners);
    }

    removeEventListener(type: string, listener: Listener): void {
        this.listeners.get(type)?.delete(listener);
    }

    close(): void {
        this.closed = true;
    }

    emit(type: string): void {
        const event =
            type === 'open' || type === 'error'
                ? new Event(type)
                : new MessageEvent(type, { data: '{}' });
        for (const listener of this.listeners.get(type) ?? []) {
            listener(event);
        }
    }
}

function mount(client: QueryClient, url?: string) {
    const scope = effectScope();
    const events = scope.run(() => useEngineEvents(client, url));
    if (events === undefined) {
        throw new Error('the effect scope did not run');
    }
    const source = FakeEventSource.last;
    if (source === undefined) {
        throw new Error('the stream was not opened');
    }
    return { scope, events, source };
}

describe('useEngineEvents', () => {
    beforeEach(() => {
        vi.stubGlobal('EventSource', FakeEventSource);
    });

    afterEach(() => {
        vi.unstubAllGlobals();
        vi.restoreAllMocks();
    });

    it('opens the default stream and moves from connecting to live', () => {
        const client = new QueryClient();
        const { scope, events, source } = mount(client);

        expect(source.url).toBe('/api/events');
        expect(events.status.value).toBe('connecting');

        source.emit('open');
        expect(events.status.value).toBe('live');

        source.emit('error');
        expect(events.status.value).toBe('offline');

        source.emit('open');
        expect(events.status.value).toBe('live');

        scope.stop();
    });

    it('listens for every engine kind and the lag frame', () => {
        const client = new QueryClient();
        const { scope, source } = mount(client);

        for (const kind of EVENT_KINDS) {
            expect(source.listeners.has(kind)).toBe(true);
        }
        expect(source.listeners.has('lag')).toBe(true);

        scope.stop();
    });

    it('invalidates the release caches when a release event arrives', () => {
        const client = new QueryClient();
        const invalidate = vi.spyOn(client, 'invalidateQueries').mockResolvedValue(undefined);
        const { scope, source } = mount(client);

        source.emit('release.matched');

        expect(invalidate).toHaveBeenCalledWith({ queryKey: queryKeys.releases });
        expect(invalidate).toHaveBeenCalledWith({ queryKey: queryKeys.review });
        expect(invalidate).toHaveBeenCalledWith({ queryKey: queryKeys.stats });

        scope.stop();
    });

    it('reloads every cache after a lag frame', () => {
        const client = new QueryClient();
        const invalidate = vi.spyOn(client, 'invalidateQueries').mockResolvedValue(undefined);
        const { scope, source } = mount(client);

        source.emit('lag');

        expect(invalidate).toHaveBeenCalledWith({ queryKey: queryKeys.activity });
        expect(invalidate).toHaveBeenCalledWith({ queryKey: queryKeys.releases });
        expect(invalidate).toHaveBeenCalledWith({ queryKey: queryKeys.library });

        scope.stop();
    });

    it('closes the stream when the owning scope stops', () => {
        const client = new QueryClient();
        const { scope, source } = mount(client);

        expect(source.closed).toBe(false);
        scope.stop();
        expect(source.closed).toBe(true);
    });

    it('accepts another stream URL', () => {
        const client = new QueryClient();
        const { scope, source } = mount(client, '/api/events?debug=1');

        expect(source.url).toBe('/api/events?debug=1');

        scope.stop();
    });
});
