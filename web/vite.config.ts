import ui from '@nuxt/ui/vite';
import tailwindcss from '@tailwindcss/vite';
import vue from '@vitejs/plugin-vue';
import { defineConfig } from 'vite';

export default defineConfig({
    plugins: [vue(), tailwindcss(), ui()],
    resolve: {
        alias: {
            '@': new URL('./src', import.meta.url).pathname,
        },
    },
    server: {
        // The Rust server owns the API and the event stream; in development
        // Vite serves only the app and forwards /api to `bakalibrary serve`.
        proxy: {
            '/api': {
                target: 'http://127.0.0.1:8790',
                changeOrigin: false,
            },
        },
    },
});
