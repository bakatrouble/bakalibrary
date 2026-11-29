import ui from '@nuxt/ui/vue-plugin';
import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query';
import { createApp } from 'vue';
import App from './App.vue';
import { router } from './router';
import './style.css';

// Server state is re-read on mount and after SSE events; the engine stream is
// the fast path, so a short stale window keeps navigation from refetching.
const queryClient = new QueryClient({
    defaultOptions: {
        queries: {
            staleTime: 5_000,
            retry: 1,
            refetchOnWindowFocus: true,
        },
    },
});

// The app is always dark: the Nuxt UI colour-mode plugin reads its preference
// from this key, and an unset key follows the system theme.
localStorage.setItem('vueuse-color-scheme', 'dark');

const app = createApp(App);
app.use(VueQueryPlugin, { queryClient });
app.use(router);
app.use(ui);
app.mount('#app');
