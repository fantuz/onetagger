<template>
<div :inert="$1t.quickTag.value.saving > 0" :aria-busy="$1t.quickTag.value.saving > 0">
    <div class='q-mt-xs q-mb-sm text-grey-5 row'>
        <!-- Search -->
        <div class="col">
            <q-input 
                dense
                debounce='150'
                v-model='filter'
                :label-slot="true"
                :aria-label="t('quicktag.searchTracks')"
                class='q-pl-md qt-search-bar'
                filled
                @update:model-value='filterTracks()'
            >
                <template v-slot:label>
                    <q-icon name="mdi-magnify" size="xs" class='q-pl-xs'></q-icon>
                </template>
            </q-input>
        </div>
    
        <!-- Sort -->
        <div class='col-9 row q-pb-sm text-caption text-weight-medium bg-darker text-grey-6 text-capitalize justify-between clickable' :style='"margin-top: 13px"'>
            <span v-for='option in sortOptions' :key='option' :data-testid='"quicktag-sort-" + option' @click='sort(option)' class='row q-pl-xs'>
                <div :class='{"text-grey-4 clickable": sortOption == option}'>{{sortLabels[option]}}</div>
                <div v-if='sortOption == option'>
                    <q-icon style='margin-bottom: 2px;' name='mdi-arrow-up' v-if='!sortDescending'></q-icon>
                    <q-icon style='margin-bottom: 2px;' name='mdi-arrow-down' v-if='sortDescending'></q-icon>
                </div>
            </span>
        </div>

        <!-- Dense tracks -->
        <div class="col-1 clickable q-mr-md text-right">
            <div class='q-pr-xs'>
                <q-btn 
                    :icon='$1t.settings.value.quickTag.thinTracks ? "mdi-view-list" : "mdi-format-list-bulleted-square"' 
                    :aria-label="$1t.settings.value.quickTag.thinTracks ? t('quicktag.showDetailedTracks') : t('quicktag.showCompactTracks')"
                    round
                    flat
                    size='sm' 
                    color='text-grey-4' 
                    :style='"margin-top: 8px"'
                    @click='$1t.settings.value.quickTag.thinTracks = !$1t.settings.value.quickTag.thinTracks'
                ></q-btn>
            </div>
        </div>
    </div>

    <!-- Stats -->
    <div class='q-mx-lg text-grey-7 q-my-xs text-caption text-center'>
        <span>{{t('quicktag.loadedFiles', { count: $1t.quickTag.value.tracks.length })}}</span>
        <span class='q-ml-md'>{{t('quicktag.filteredFiles', { count: tracks.length })}}</span>
        <span v-if='$1t.quickTag.value.failed.length != 0'><span class='q-ml-md'>{{t('quicktag.failedFiles', { count: $1t.quickTag.value.failed.length })}}</span>
            <span class='monospace text-bold' @click='failedDialog = true'>
                <span class='text-weight-medium show-link cursor-pointer'>{{t('quicktag.showDetails')}}</span>
            </span>
        </span>
        
        <span class='q-ml-md text-caption cursor-pointer' :style='"margin-left: 13px"' v-if='$1t.quickTag.value.isLimited()' @click='$1t.loadQuickTag(undefined, false)'>
            {{t('quicktag.loadingCapped', { count: 500 })}} <span class='q-ml-xs text-weight-medium show-link cursor-pointer'>{{t('quicktag.showAll')}}</span>
        </span>
    </div>


    <div v-if='$1t.quickTag.value.loading' class='row items-center q-px-md q-mb-xs'>
        <q-linear-progress indeterminate class='col' color='primary' />
        <q-btn flat dense size='sm' @click='$1t.cancelQuickTagLoad()'>{{t('common.cancel')}}</q-btn>
    </div>
    <!-- Rows outside the viewport are recycled in both display modes. -->
    <q-virtual-scroll data-testid='quicktag-list' v-if='$1t.quickTag.value.tracks.length > 0' ref='tracklist'
        :key='$1t.settings.value.quickTag.thinTracks ? "thin" : "full"'
        :items='tracks' :virtual-scroll-item-size='$1t.settings.value.quickTag.thinTracks ? 32 : 116'
        class='tracklist qt-full-height' :class='{"qt-height": $1t.quickTag.value.track}'>
        <template #default='{ item, index }'>
            <div data-testid='quicktag-row' :key='item.path' :style='`min-height: ${$1t.settings.value.quickTag.thinTracks ? 32 : 116}px`'
                @click='(event: MouseEvent) => trackClick(item, event)'>
                <QuickTagTileThin v-if='$1t.settings.value.quickTag.thinTracks' :track='item' :odd='index % 2 === 1' />
                <QuickTagTile v-else :track='item' :no-art-cache='noArtCacheList.includes(item.path)' />
                <QuickTagContextMenu @manual-tag='onManualTag(item.path)' :path='item.path' />
            </div>
        </template>
    </q-virtual-scroll>
    <div v-if='$1t.quickTag.value.tracks.length > 0 && tracks.length === 0' class='text-center text-h5 text-grey-6 q-my-lg'>{{t('quicktag.noResults')}}</div>

    <div v-if='$1t.quickTag.value.tracks.length == 0' class='qtbg-container qt-full-height'>
        <!-- Loading -->
        <div v-if='$1t.lock.value.locked' class='row justify-center'>
            <q-circular-progress indeterminate color='primary' size='64px'></q-circular-progress>
        </div>

        <!-- No path selected -->
        <div @click='selectFolder' v-if='!$1t.lock.value.locked'>
            <div class='text-center text-subtitle2 text-bold text-primary q-my-sm text-uppercase'>{{t('quicktag.noFolderSelected')}}</div>
            <div class='text-center text-subtitle2 text-grey-6'>{{t('quicktag.selectFolderHint')}}</div>
            
            <div class="q-pa-lg q-mt-lg">
                <div class="row q-py-xs text-caption text-grey-6 text-weight-medium text-right">
                    <div class="col">
                        {{t('quicktag.playPause')}}
                    </div>

                    <div class="col text-body text-weight-bold text-grey-6 text-left">
                    <q-icon name='mdi-keyboard-space' class='keybind-icon'></q-icon>
                    </div>            
                </div>

                <div class="row text-body q-py-xs text-caption text-grey-6 text-weight-medium text-right">
                    <div class="col">
                        {{t('quicktag.seek')}}
                    </div>
                    <div class="col text-body text-weight-bold text-grey-6 text-left">
                        <q-icon name='mdi-chevron-left' class='keybind-icon q-mr-xs'></q-icon> / <q-icon name='mdi-chevron-right' class='keybind-icon'></q-icon>
                    </div>           
                </div>
                <div class="row text-body q-py-xs text-caption text-grey-6 text-weight-medium text-right">
                    <div class="col">
                        {{t('quicktag.switchTrack')}}
                    </div>
                    <div class="col text-body text-weight-bold text-grey-6 text-left">
                        <q-icon name='mdi-chevron-up' class='keybind-icon q-mr-xs'></q-icon> / <q-icon name='mdi-chevron-down' class='keybind-icon'></q-icon>
                    </div>           
                </div>
                <div class="row text-body q-py-xs text-caption text-grey-6 text-weight-medium text-right">
                    <div class="col">
                        {{t('quicktag.selectMultiple')}}
                    </div>
                    <div class="col text-body text-weight-bold text-grey-6 text-left">
                        <q-icon name='mdi-apple-keyboard-control' class='keybind-icon q-mr-xs'></q-icon> + <span class='keybind-icon q-px-sm text-uppercase'>{{t('quicktag.click')}}</span>
                    </div>           
                </div>
                <div class="row text-body q-py-xs text-caption text-grey-6 text-weight-medium text-right">
                    <div class="col">
                        {{t('quicktag.saveShortcut')}}
                    </div>
                    <div class="col text-body text-weight-bold text-grey-6 text-left">
                        <q-icon name='mdi-apple-keyboard-control' class='keybind-icon q-mr-xs'></q-icon> + <span class='keybind-icon q-px-sm'>S</span>
                    </div>           
                </div>
                <div class="row text-body q-py-xs text-caption text-grey-6 text-weight-medium text-right">
                    <div class="col">
                        {{t('quicktag.deleteShortcut')}}
                    </div>
                    <div class="col text-body text-weight-bold text-grey-6 text-left">
                        <q-icon name='mdi-apple-keyboard-control' class='keybind-icon q-mr-xs'></q-icon> + <span class='keybind-icon q-px-sm'>DEL</span>
                    </div>           
                </div>
                <div class="row text-body q-py-xs text-caption text-grey-6 text-weight-medium text-right">
                    <div class="col">
                        {{t('quicktag.confirmShortcut')}}
                    </div>
                    <div class="col text-body text-weight-bold text-grey-6 text-left">
                        <q-icon name='mdi-keyboard-return' class='keybind-icon'></q-icon>
                    </div> 
                </div>
                <div class="row text-body q-py-xs text-caption text-grey-6 text-weight-medium text-right">
                    <div class="col">
                        {{t('quicktag.contextMenuShortcut')}}
                    </div>
                    <div class="col text-body text-weight-bold text-grey-6 text-left">
                        <span class='keybind-icon q-px-sm text-uppercase'>{{t('quicktag.rightClick')}}</span>
                    </div> 
                </div>
            </div>
        </div>
    </div>
            
    
    <!-- Save dialog -->
    <q-dialog v-model='saveDialog' :persistent='$1t.quickTag.value.saving > 0' @hide='$1t.cancelPendingQTTrack()'>
        <q-card>
            <q-card-section>
                <div class='text-h6 text-grey-3'>{{t('quicktag.unsavedChanges')}}</div>
            </q-card-section>
            <q-card-section>
                <div class='text-grey-3'>{{t('quicktag.saveChangesQuestion')}}</div>
            </q-card-section>
            <q-card-actions align='right'>
                <q-btn color='red' flat text :disable='$1t.quickTag.value.saving > 0' @click='saveDialogCallback(false)'>{{t('quicktag.discard')}}</q-btn>
                <q-btn color='primary' flat text :disable='$1t.quickTag.value.saving > 0' @click='saveDialogCallback(true)' ref='saveButton'>{{t('quicktag.save')}}</q-btn>
            </q-card-actions>
        </q-card>
    </q-dialog>

    <!-- Note tag dialog -->
    <q-dialog v-model='noteDialog' @show='onNoteDialogShow'>
        <q-card v-if='$1t.quickTag.value.track' :inert='$1t.quickTag.value.saving > 0'>
            <q-card-section>
                <div class='text-h6'>{{t('quicktag.customNote')}}</div>
            </q-card-section>
            <q-card-section>
                <q-input
                    filled
                    dense
                    :label="t('quicktag.noteTag')"
                    style='width: 256px;'
                    :model-value='$1t.quickTag.value.track.getNote()'
                    @update:model-value='(d: any) => $1t.quickTag.value.track!.setNote(d)'
                    @keyup.enter="noteDialog = false"
                    ref='noteDialogInput'
                ></q-input>
            </q-card-section>
        </q-card>
    </q-dialog>

    <!-- Failed files dialog -->
    <q-dialog v-model='failedDialog'>
        <q-card class='q-pa-md'>
            <q-card-section>
                <div class='text-subtitle2 text-bold text-center text-red text-uppercase'>{{t('quicktag.failedToLoad')}}</div>
            </q-card-section>
            <q-card-section>
                <div>
                    <div v-for='failed in $1t.quickTag.value.failed' class='q-my-sm'>
                        <div class='text-subtitle3 text-grey-4 monospace'>{{failed.path}}</div>
                        <div class='text-body2 text-red'>{{failed.error}}</div>
                    </div>
                </div>
            </q-card-section>
            <q-card-section horizontal>
                <q-space></q-space>
                <q-btn flat color='primary' @click='failedDialog = false'>{{t('quicktag.close')}}</q-btn>
            </q-card-section>
        </q-card>
    </q-dialog>

    <!-- Manual Tagger -->
    <ManualTag :path='manualTagPath' @exit='onManualTagDone'></ManualTag>

</div>
</template>

<script lang='ts' setup>
import { useI18n } from 'vue-i18n';
import { useQuasar } from 'quasar';
import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue';
import { get1t } from '../scripts/onetagger.js';
import { QTTrack } from '../scripts/quicktag.js';
import { QuickTagList } from '../scripts/quicktaglist';

import ManualTag from '../components/ManualTag.vue';
import QuickTagTile from '../components/QuickTagTile.vue';
import QuickTagTileThin from '../components/QuickTagTileThin.vue';
import QuickTagContextMenu from '../components/QuickTagContextMenu.vue';

const $1t = get1t();
const $q = useQuasar();
const { t } = useI18n({ useScope: 'global' });
const sortOptions = ['title', 'artist', 'mood', 'energy', 'genre', 'year', 'bpm', 'key', 'custom'];
// Labels react to locale changes; saved sort values remain stable identifiers.
const sortLabels = computed<Record<string, string>>(() => ({
    title: t('quicktag.sortTitle'), artist: t('quicktag.sortArtist'),
    mood: t('quicktag.sortMood'), energy: t('quicktag.sortEnergy'),
    genre: t('quicktag.sortGenre'), year: t('quicktag.sortYear'),
    bpm: t('quicktag.sortBpm'), key: t('quicktag.sortKey'), custom: t('quicktag.sortCustom'),
}));
const saveDialog = ref(false);
const noteDialog = ref(false);
const filter = ref<string | undefined>(undefined);
const sortDescending = ref(false);
const sortOption = ref('title');
const failedDialog = ref(false);
const manualTagPath = ref<string | undefined>(undefined);
const noArtCacheList = ref<string[]>([])

let afterSave: undefined | Function = undefined;

// Click on track card
function trackClick(track: QTTrack, event: MouseEvent) {
    // Add track to list
    if (event.ctrlKey || event.metaKey || ($1t.info.value.os == 'macos' && event.altKey)) {
        event.preventDefault();
        event.stopPropagation();
        event.stopImmediatePropagation();
        
        selectionAnchor = track.path;
        $1t.toggleQTTrack(track);
        return;
    }

    // Expand to add range of tracks to list
    if (event.shiftKey) {
        event.preventDefault();
        event.stopPropagation();
        event.stopImmediatePropagation();

        // No existing selection to expand
        const selectionCursor = selectionAnchor === undefined ? undefined : positions.value.get(selectionAnchor);
        if (selectionCursor === undefined) {
            return;
        }

        const currentIndex = positions.value.get(track.path);
        if (currentIndex === undefined) return;
        const startIndex = Math.min(selectionCursor, currentIndex);
        const endIndex = Math.max(selectionCursor, currentIndex);

        for (let i = startIndex; i <= endIndex; i++) {
            $1t.addQTTrack(tracks.value[i]);
        }

        selectionAnchor = track.path;
        return;
    }

    // Prevent clicking on same track
    if ($1t.quickTag.value.track.isSelected(track)) return;
    selectionAnchor = track.path;
    $1t.loadQTTrack(track);
}

// Save dialog callback
async function saveDialogCallback(save: boolean) {
    if (save) {
        if (!await $1t.saveQTTrack()) return;
        $q.notify({
            message: t('quicktag.tagsSaved'),
            color: 'primary',
            textColor: 'black',
            timeout: 500,
            position: 'top-right'
        });
    }
    $1t.loadQTTrack(undefined, true);
    saveDialog.value = false;
    // focus on custom tags fix
    setTimeout(() => { $1t.quickTagUnfocus(); }, 50);

    // Do after save action
    if (afterSave) {
        afterSave();
        afterSave = undefined;
    }
}

// Select folder and load tracks
function selectFolder() {
    $1t.browse('qt');
}

// Focus
const noteDialogInput = ref<HTMLElement | undefined>();
function onNoteDialogShow() {
    noteDialogInput.value?.focus();
}

// Sort by option
function sort(option: string) {
    if (sortOption.value != option) {
        // reset sort direction
        sortDescending.value = false;
        sortOption.value = option;
    } else {
        sortDescending.value = !sortDescending.value;
    }
    // Preserve edited selections until the user saves or discards them.
    if (!$1t.quickTag.value.track.isChanged()) $1t.quickTag.value.track.removeAll();
    filterTracks();
}

const list = new QuickTagList<QTTrack>();
const tracks = shallowRef<QTTrack[]>([]);
// The source track objects stay reactive. The visible order changes as one array.
const positions = computed(() => {
    const byPath = new Map<string, number>();
    tracks.value.forEach((track, index) => {
        if (!byPath.has(track.path)) byPath.set(track.path, index);
    });
    return byPath;
});

function filterTracks() {
    tracks.value = list.visible($1t.quickTag.value.tracks, sortOption.value, sortDescending.value, filter.value);
    const selection = $1t.quickTag.value.track;
    if (selection.tracks.length && !selection.isChanged() &&
        selection.tracks.some(track => !positions.value.has(track.path))) {
        selection.removeAll();
    }
    if (!selection.tracks.length) {
        selectionAnchor = undefined;
        selectionDirection = 0;
    }
}

function findIndex(highest = true) {
    let result = -1;
    for (const track of $1t.quickTag.value.track.tracks) {
        const index = positions.value.get(track.path);
        if (index !== undefined && (result === -1 || (highest ? index > result : index < result))) result = index;
    }
    return result;
}

// Open manual tag
async function onManualTag(path: string) {
    // Wait for save
    if ($1t.quickTag.value.track.isChanged()) {
        let promise = new Promise((res, _) => afterSave = res);
        $1t.onQuickTagEvent('onUnsavedChanges');
        await promise;
    }
    $1t.quickTag.value.track.removeAll();

    // Open
    manualTagPath.value = path;
}

// Manual tagging done
function onManualTagDone() {
    noArtCacheList.value.push(manualTagPath.value!);
    manualTagPath.value = undefined;
    $1t.loadQuickTag();
}

/// Export playlist from selected tracks or filtered
function generatePlaylist() {
    let paths = $1t.quickTag.value.track.tracks.map(t => t.path);
    if (paths.length == 0) {
        paths = tracks.value.map(t => t.path);
    }
    $1t.send('generatePlaylist', { paths });
}

// Scroll to track index
const tracklist = ref<{ $el: HTMLElement; scrollTo: (index: number, edge?: 'center') => void }>();
function scrollToIndex(index: number) { tracklist.value?.scrollTo(index, 'center'); }

let filterTimer: ReturnType<typeof setTimeout> | undefined;
function scheduleRefresh() {
    // Coalesce incoming batches and same-length replacements from a multi-track save.
    if (filterTimer !== undefined) return;
    filterTimer = setTimeout(() => {
        filterTimer = undefined;
        filterTracks();
    }, 50);
}
watch(() => [$1t.quickTag.value.tracks, $1t.quickTag.value.tracks.length], scheduleRefresh);

/// Index of track for selection cursor
let selectionAnchor: string | undefined;
let selectionDirection = 0;


const saveButton = ref<any>();
onMounted(() => {
    $1t.onQuickTagEvent = (action, data) => {
        switch (action) {
            // Save dialog
            case 'onUnsavedChanges':
                // Autosave enabled
                if ($1t.settings.value.quickTag.autosave) {
                    saveDialogCallback(true);
                    return;
                }

                saveDialog.value = true;
                setTimeout(() => {
                    saveButton.value?.$el.focus()
                }, 100);
                break;

            // Note tag updated
            case 'onNoteTag':
                noteDialog.value = true;
                break;

            // Change track position relatively
            case 'changeTrack':
                var offset = data.offset as number;
                // Get largest index from selected tracks
                var i = findIndex(offset > 0);
                // Load next track
                if (i != -1 && (i + offset) < tracks.value.length && (i + offset) >= 0) {
                    $1t.loadQTTrack(tracks.value[i + offset], data.force??false, data.autoPlay === true);
                }
                break;

            // Add track to selection
            case 'addTrack':
                var offset = data.offset as number;
                
                // Update cursor
                if (offset == 0 || $1t.quickTag.value.track.tracks.length == 0) {
                    break;
                }
                if ($1t.quickTag.value.track.tracks.length == 1) {
                    selectionAnchor = $1t.quickTag.value.track.tracks[0].path;
                }
                var i = selectionAnchor === undefined ? -1 : (positions.value.get(selectionAnchor) ?? -1);

                // Save directions and offsets to make the shift select working
                var normOffset = Math.min(Math.max(offset, -1), 1);
                if ($1t.quickTag.value.track.tracks.length > 1 && selectionDirection != 0 && selectionDirection != normOffset) {
                    offset = 0;
                }

                // Load next track
                if (i != -1 && (i + offset) < tracks.value.length && (i + offset) >= 0) {
                    // Save correct direction and offset
                    selectionAnchor = tracks.value[i + offset].path;
                    selectionDirection = normOffset;

                    $1t.toggleQTTrack(tracks.value[i + offset]);
                }
                break;

            case 'focusSearch':
                break

            case 'quickTagLoad':
                if ($1t.settings.value.quickTag.trackIndex == -1 || $1t.quickTag.value.tracks.length == 0 || $1t.lock.value.locked) return;
                // Reload last opened track track
                setTimeout(() => {
                    $1t.loadQTTrack($1t.quickTag.value.tracks[$1t.settings.value.quickTag.trackIndex]);
                    $1t.settings.value.quickTag.trackIndex = -1;
                }, 50);

                break;

            case 'onDeleteTrack':
                // Confirm dialog
                $q.dialog({
                    title: t('quicktag.deleteFile'),
                    message: t('quicktag.deleteFilesQuestion'),
                    persistent: false,
                    ok: {
                        color: 'red'                        
                    },
                    cancel: {
                        color: ''
                    }
                }).onOk(() => {
                    $1t.player.value.stop();
                    $1t.send('deleteFiles', { paths: $1t.quickTag.value.track.tracks.map(t => t.path) });
                    setTimeout(() => {
                        $1t.quickTag.value.track.removeAll();
                        $1t.loadQuickTag();
                    }, 50);
                });
                break;

            case 'quickTagSaved':
                list.invalidate();
                scheduleRefresh();
                break;

            // Manual tag trigger
            case 'onManualTag':
                onManualTag(data.path);
                return;

            case 'generatePlaylist':
                generatePlaylist();
                break;
                
            default:
                console.log(`Unknown QT Event: ${action} ${data}`);
                break;
        }
    }

    // Restore sort state
    sortOption.value = $1t.settings.value.quickTag.sortOption||'title';
    sortDescending.value = $1t.settings.value.quickTag.sortDescending === true;

    // Load tracks if path available
    $1t.loadQuickTag();
});

onUnmounted(() => {
    list.invalidate();
    $1t.cancelQuickTagLoad();
    clearTimeout(filterTimer);
    // Save track index if single
    if ($1t.quickTag.value.track.tracks.length == 1) {
        $1t.settings.value.quickTag.trackIndex = $1t.quickTag.value.tracks.findIndex((t) => $1t.quickTag.value.track.tracks[0].path == t.path);
    } else {
        $1t.settings.value.quickTag.trackIndex = -1;
    }

    // Save sorting
    $1t.settings.value.quickTag.sortOption = sortOption.value;
    $1t.settings.value.quickTag.sortDescending = sortDescending.value;

});

/// Scroll to position
watch(() => {
    const selected = $1t.quickTag.value.track.tracks;
    return selected.length === 1 ? selected[0].path : undefined;
}, path => {
    const index = path === undefined ? undefined : positions.value.get(path);
    if (index !== undefined) scrollToIndex(index);
});

</script>

<style lang='scss'>
.tracklist {
    overflow-y: auto;
    overflow-x: auto;
}

.qtbg-container {
    display: flex;
    flex-direction: column;
    justify-content: center;
    cursor: pointer;
    margin-top: -30px;
}

.qt-full-height {
    height: calc(100vh - 195px);
}

.qt-height {
    height: calc(100vh - 279px);
}

.keybind-icon {
    padding: 4px;
    border-radius: 2px;
    background: #262828;
    margin-bottom: 4px;
    margin-left: 4px;
}

.bar-bg {
    background: #00ff00;
}

.show-link {
    color: gray;
    text-decoration-line: underline;
}
.show-link:hover {
    color: #f0f0f0;
    text-decoration-line: underline;
}


.qt-search-bar {
    background-color: transparent !important;
    background: transparent !important;
}

.qt-search-bar * {
    background-color: transparent !important;
    background: transparent !important;
}


</style>
