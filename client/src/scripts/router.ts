import { createRouter, createWebHashHistory } from 'vue-router';

import Index from '../views/Index.vue';

const TagEditor = () => import('../views/TagEditor.vue');
const Renamer = () => import('../views/Renamer.vue');
const AutotaggerStatus = () => import('../views/AutotaggerStatus.vue');
const Autotagger = () => import('../views/Autotagger.vue');
const QuickTag = () => import('../views/QuickTag.vue');
const AudioFeatures = () => import('../views/AudioFeatures.vue');

const history = createWebHashHistory();

const routes = [
    {
        path: '/',
        component: Index
    },
    {
        path: '/autotagger',
        component: Autotagger
    },
    {
        path: '/autotagger/status',
        component: AutotaggerStatus
    },
    {
        path: '/quicktag',
        component: QuickTag
    },
    {
        path: '/audiofeatures',
        component: AudioFeatures
    },
    {
        path: '/audiofeatures/status',
        component: AutotaggerStatus
    },
    {
        path: '/tageditor',
        component: TagEditor
    },
    {
        path: '/renamer',
        component: Renamer
    }
];

const router = createRouter({
    history,
    routes
});

export default router;
