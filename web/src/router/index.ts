import { createRouter, createWebHistory, type RouteRecordRaw } from 'vue-router';

export const routes: RouteRecordRaw[] = [
    { path: '/', name: 'home', component: () => import('../pages/Home.vue') },
    // Unknown URLs belong to the app shell, not a 404 page: the reverse proxy
    // serves index.html for every non-/api path.
    { path: '/:pathMatch(.*)*', redirect: '/' },
];

export const router = createRouter({
    history: createWebHistory(import.meta.env.BASE_URL),
    routes,
});
