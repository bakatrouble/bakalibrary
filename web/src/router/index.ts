import { createRouter, createWebHistory, type RouteRecordRaw } from 'vue-router';

export const routes: RouteRecordRaw[] = [
    { path: '/', name: 'dashboard', component: () => import('../pages/Dashboard.vue') },
    { path: '/review', name: 'review', component: () => import('../pages/Review.vue') },
    { path: '/releases', name: 'releases', component: () => import('../pages/Releases.vue') },
    {
        path: '/releases/:id(\\d+)',
        name: 'release',
        component: () => import('../pages/Release.vue'),
        props: (route) => ({ id: Number(route.params.id) }),
    },
    { path: '/library', name: 'library', component: () => import('../pages/Library.vue') },
    { path: '/grid', name: 'grid', component: () => import('../pages/Grid.vue') },
    { path: '/plan', name: 'plan', component: () => import('../pages/Plan.vue') },
    { path: '/problems', name: 'problems', component: () => import('../pages/Problems.vue') },
    { path: '/cleanup', name: 'cleanup', component: () => import('../pages/Cleanup.vue') },
    { path: '/activity', name: 'activity', component: () => import('../pages/Activity.vue') },
    { path: '/settings', name: 'settings', component: () => import('../pages/Settings.vue') },
    // Unknown URLs belong to the app shell, not a 404 page: the reverse proxy
    // serves index.html for every non-/api path.
    { path: '/:pathMatch(.*)*', redirect: '/' },
];

export const router = createRouter({
    history: createWebHistory(import.meta.env.BASE_URL),
    routes,
});
