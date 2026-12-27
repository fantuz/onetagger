<template>
<div
    @dragover.prevent='drag = true'
    @dragleave.prevent='drag = false'
    @drop.prevent='drop'
    data-testid='playlist-drop-zone'
>
    <q-card flat class='elevation-4' :class='{"bg-highlight": drag, "playlist-drop-zone": !drag}' v-if='!tiny'>
        <q-card-section>
            <div 
                style='width: 100%; height: 50px;'
                class='justify-center text-center row items-center'
            >
                <span class='text-subtitle1 text-grey-4' v-if='!filename'>
                    <q-icon name='mdi-playlist-music' size='sm' class='q-pr-sm q-pb-xs text-grey-6'></q-icon>
                    {{ t('common.playlistDrop') }}
                </span>
                <div v-if='filename'>
                    <q-icon name='mdi-playlist-music' size='sm' class='q-pr-sm q-pb-xs' color='primary'></q-icon>
                    <span class='text-subtitle1 text-grey-4'>{{filename}}</span>
                    <q-btn @click.stop='editBaseFolder' icon='mdi-folder-outline' flat round class='q-ml-sm q-mb-xs'
                        :aria-label="t('common.selectFolder')" data-testid='playlist-base-folder'></q-btn>
                    <q-btn @click='remove' icon='mdi-delete' color='red' flat round class='q-ml-sm q-mb-xs'></q-btn>
                </div>
            </div>
        </q-card-section>
    </q-card>

    <!-- Tiny mode -->
    <div v-if='tiny'>
        <q-btn
            dense
            class='q-mr-sm text-body2 text-capitalize' :style='"margin-top: 4px;"'            
            icon='mdi-playlist-music'
            :color='(drag || filename) ? "primary" : undefined'
            @click='filename ? remove() : true'
            :label="t('common.playlist')"
        >
            <q-tooltip>
                {{ t('common.playlistHint') }}
            </q-tooltip>
        </q-btn>
        <q-btn v-if='filename' @click.stop='editBaseFolder' icon='mdi-folder-outline' flat round dense
            :aria-label="t('common.selectFolder')" data-testid='playlist-base-folder'></q-btn>
    </div>
    <q-dialog v-model='showBaseFolder'>
        <q-card style='min-width: 360px; max-width: 90vw' @click.stop>
            <q-card-section class='text-subtitle1'>
                {{ t('common.playlist') }} · {{ t('common.selectFolder') }}
            </q-card-section>
            <q-card-section>
                <q-input v-model='baseDraft' :label="t('common.path')" filled autofocus
                    data-testid='playlist-base-path' @keyup.enter='applyBaseFolder'></q-input>
            </q-card-section>
            <q-card-actions align='right'>
                <q-btn flat :label="t('common.cancel')" v-close-popup></q-btn>
                <q-btn flat color='primary' :label="t('common.ok')" @click='applyBaseFolder'></q-btn>
            </q-card-actions>
        </q-card>
    </q-dialog>
</div>
</template>

<script lang='ts' setup>
import { useI18n } from 'vue-i18n';
const { t } = useI18n({ useScope: 'global' });

import { computed, PropType, ref } from 'vue';
import { Playlist } from '../scripts/utils';

const { modelValue, tiny, canChange } = defineProps({
    modelValue: { type: Object as PropType<Playlist> },
    tiny: { default: false, type: Boolean },
    canChange: { type: Function as PropType<() => boolean> },
});
const drag = ref(false);
const playlist = ref<Playlist | undefined>(modelValue?.data ? modelValue : undefined);
const filename = computed(() => playlist.value?.filename);
const showBaseFolder = ref(false);
const baseDraft = ref('');
const emit = defineEmits(['update:model-value']);
let loadId = 0;

function drop(e: DragEvent) {
    drag.value = false;
    const files = e.dataTransfer?.files;
    if (!files || files.length !== 1) return;
    const file = files[0];
    if (!isPlaylist(file) || canChange?.() === false) return;
    const id = ++loadId;
    const reader = new FileReader();
    reader.onload = () => {
        if (id !== loadId || typeof reader.result !== 'string' || canChange?.() === false) return;
        showBaseFolder.value = false;
        playlist.value = { data: reader.result, format: 'm3u', filename: file.name };
        emit('update:model-value', playlist.value);
    };
    reader.readAsDataURL(file);
}

function isPlaylist(file: File) {
    // Browsers and operating systems disagree on playlist MIME types.
    return /\.m3u8?$/i.test(file.name) ||
        ['audio/mpegurl', 'audio/x-mpegurl', 'application/x-mpegurl', 'application/vnd.apple.mpegurl']
            .includes(file.type.toLowerCase());
}

function editBaseFolder() {
    if (!playlist.value) return;
    baseDraft.value = playlist.value.basePath ?? '';
    showBaseFolder.value = true;
}

function applyBaseFolder() {
    if (!playlist.value || canChange?.() === false) return;
    playlist.value = { ...playlist.value, basePath: baseDraft.value || undefined };
    showBaseFolder.value = false;
    emit('update:model-value', playlist.value);
}

function remove() {
    if (canChange?.() === false) return;
    ++loadId;
    showBaseFolder.value = false;
    playlist.value = undefined;
    emit('update:model-value', {} as Playlist);
}

</script>

<style lang='scss'>
.playlist-drop-zone {
    background-color: #99999910 !important;
}
</style>
