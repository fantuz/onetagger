<template>
<div class='q-px-md column no-wrap full-height'>

    <!-- Path -->
    <div class='text-weight-bold clickable path-display q-my-md' v-if='!editPath'>
        <div class='row inline'>
            <span style="direction:ltr;">
                <span @click='browse' dir='ltr' class='text-primary monospace q-pr-xs'>{{path}}</span>
                <q-icon name='mdi-pencil' class='q-pb-xs' @click='editPath = true'></q-icon>
            </span>
        </div>
    </div>
    <div class='q-my-sm' v-if='editPath'>
        <form @submit.prevent='loadFiles()'>
            <q-input outlined dense dir='ltr' v-model='path' @blur='editPath = false'></q-input>
        </form>
    </div>


    <div class='q-mt-sm col column no-wrap'>

        <!-- Filter -->        
        <q-input dense filled :label="t('quicktag.filter')" class='q-mb-sm' v-model='filter'></q-input>

        <!-- Parent -->
        <div class='q-mb-sm clickable te-file' @click='loadFiles("..")'>
            <q-icon size='xs' class='q-mb-xs text-grey-5' name='mdi-folder-upload'></q-icon>
            <span class='q-ml-sm text-caption text-grey-5'>{{t('quicktag.parentFolder')}}</span>
        </div>

        <!-- Files -->
        <q-virtual-scroll class='col' data-testid='quicktag-folders' :items='files' :virtual-scroll-item-size='24' v-slot='{ item: file }'>
            <div :key='file.path' class='clickable te-file' @click='(file.dir || file.playlist) ? loadFiles(file.filename) : loadFiles(file.path)'
                :class='file.path === $1t.settings.value.path ? "text-primary" : "text-grey-5"'
            >
                <q-icon size='xs' class='q-mb-xs text-grey-5' v-if='!file.dir && !file.playlist' name='mdi-music'></q-icon>
                <q-icon size='xs' class='q-mb-xs text-grey-5' v-if='file.dir' name='mdi-folder'></q-icon>
                <q-icon size='xs' class='q-mb-xs text-grey-5' v-if='file.playlist' name='mdi-playlist-music'></q-icon>
                <span class='q-ml-sm text-caption'>{{file.filename}}</span>
            </div>
        </q-virtual-scroll>

    </div>

</div>
</template>

<script lang='ts' setup>
import { useI18n } from 'vue-i18n';
import { computed, onMounted, onUnmounted, ref, shallowRef } from 'vue';
import '../assets/file-browser.css';
import { get1t } from '../scripts/onetagger.js';

const $1t = get1t();
const { t } = useI18n({ useScope: 'global' });
const path = ref($1t.settings.value.path);
interface FolderEntry {
    path: string;
    filename: string;
    dir: boolean;
    playlist: boolean;
}

const entries = shallowRef<FolderEntry[]>([]);
const filter = ref('');
const files = computed(() => {
    const term = filter.value.toLowerCase();
    return term.trim() ? entries.value.filter(file => file.filename.toLowerCase().includes(term)) : entries.value;
});
let initial = true;
const editPath = ref(false);

function loadFiles(f?: string) {
    $1t.send('quickTagFolder', {path: path.value, subdir: f});
}

function browse() {
    $1t.browse('qt', path.value);
}

function onBrowserEvent(json: any) {
    switch (json.action) {
        case 'quickTagFolder':
            if (!initial) {
                $1t.settings.value.path = json.path;
                $1t.loadQuickTag();
            }
            initial = false;
            // A selected playlist stays highlighted in its containing directory.
            if (!json.files.length && entries.value.some(file => file.playlist && file.path === json.path)) return;
            entries.value = json.files;
            path.value = json.path;
            break;
        case 'pathUpdate':
            initial = true;
            $1t.send('quickTagFolder', { path: $1t.settings.value.path, subdir: '..' });
    }
}

onMounted(() => {
    $1t.onQuickTagBrowserEvent = onBrowserEvent;
    loadFiles('..');
});

onUnmounted(() => {
    if ($1t.onQuickTagBrowserEvent === onBrowserEvent) $1t.onQuickTagBrowserEvent = () => {};
});

</script>
