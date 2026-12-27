<template>
<q-dialog ref="dialogRef" @hide="onDialogHide">
<q-card class='dev-tools-card'>
    <!-- Title -->
    <q-card-section>
        <div class='text-subtitle1 text-bold text-center text-primary'>{{ t('common.developerTools') }}</div>
    </q-card-section>

    <!-- Body -->
    <q-card-section class='text-body2'>
        <div>{{ t('common.versionLabel') }} <span class='monospace'>{{ $1t.info.value.version }}</span></div>
        <div>{{ t('common.commit') }} <span class='monospace'>{{ $1t.info.value.commit }}</span></div>
        <div>{{ t('common.os') }} <span class='monospace'>{{ $1t.info.value.os }}</span></div>
        <div>{{ t('common.customPlatformsLabel') }} <span class='monospace'>{{ $1t.info.value.platforms.filter(p => !p.builtIn).map(p => p.platform.id) }}</span></div>
        <div>{{ t('common.dataDirectory') }} <span class='monospace'>{{ $1t.info.value.dataDir }}</span></div>
        <div>{{ t('common.workingDirectory') }} <span class='monospace'>{{ $1t.info.value.workDir }}</span></div>
        <div>{{ t('common.startContext') }} <span class='monospace'>{{ $1t.info.value.startContext }}</span></div>
        <div>{{ t('common.platformCompat') }} <span class='monospace'>{{ $1t.info.value.customPlatformCompat }}</span></div>
        <div>
            <q-checkbox @update:model-value="(v: any) => {$1t.settings.value.devtools = v; $1t.saveSettings(true)}" :model-value='$1t.settings.value.devtools' :label="t('common.enableWebDevTools')"></q-checkbox>
        </div>

        <!-- Actions -->
        <div class='q-my-sm'></div>
        <q-btn class='q-mr-sm' outline color='primary' @click='reload()'>{{ t('common.reload') }}</q-btn>
        <q-btn class='q-mx-sm' outline color='primary' @click='devServer()'>{{ t('common.devServer') }}</q-btn>
        <q-btn class='q-mx-sm' outline color='primary' @click='devtools()'>{{ t('common.openWebDevTools') }}</q-btn>
        <q-btn class='q-mx-sm' outline color='primary' @click='$1t.send("openSettingsFolder")'>{{ t('common.openDataFolder') }}</q-btn>
        <div class='q-my-sm'></div>

        <!-- Log -->
        <div class='q-py-sm text-bold monospace'>
            {{ t('common.log') }}
        </div>
        <q-virtual-scroll ref='logRef' :items='log' v-slot='{ item, index }' style='max-height: calc(100vh - 480px);'>
            <div :key='index'>
                <span class='monospace text-bold'>{{ item.time }} &nbsp;</span>
                <span class='monospace text-bold' :class='`text-${levelColor(item.level)}`'> {{ item.level }} &nbsp;</span>
                <span class='monospace text-bold'> {{ item.module }} &nbsp;</span>
                <span class='monospace text-bold' v-if='item.count > 1'> x{{ item.count }}</span>
                <br>
                <span class='monospace'>{{ item.line }}</span>
                <br><br>
            </div>
        </q-virtual-scroll>
        <div class='q-pt-sm row'>
            <div class='q-mt-xs q-pt-xs text-bold text-primary clickable monospace' @click='fullLog = !fullLog'>{{ t('common.showFull') }}</div>
            <div class='q-mt-xs q-pt-xs text-bold q-ml-md text-primary clickable monospace' @click='logBottom()'>{{ t('common.bottom') }}</div>
            <!-- Filter -->
            <q-checkbox
                v-for='level in levels'
                :model-value="filterLevels.includes(level)"
                @update:model-value="filterLevel(level)"
                :label='level'
                class='q-mx-sm'
                :key='level'
            ></q-checkbox>
        </div>
    </q-card-section>


</q-card>
</q-dialog>
</template>

<script lang='ts' setup>
import { useI18n } from 'vue-i18n';
const { t } = useI18n({ useScope: 'global' });

import { useDialogPluginComponent } from 'quasar';
import { parseLog } from '../scripts/log';
import { get1t } from '../scripts/onetagger';
import { computed, onMounted, ref } from 'vue';

const { dialogRef, onDialogHide } = useDialogPluginComponent();
const $1t = get1t();
const logRef = ref(null);
const fullLog = ref(false);
const filterLevels = ref<string[]>(['DEBUG', 'WARN', 'ERROR', 'INFO']);

const levels = ['DEBUG', 'WARN', 'ERROR', 'INFO'];

defineEmits([
    ...useDialogPluginComponent.emits
]);

// Add level to filter
function filterLevel(level: string) {
    let i = filterLevels.value.indexOf(level);
    if (i != -1) {
        filterLevels.value.splice(i, 1);
        return;
    }
    filterLevels.value.push(level);
}

function reload() {
    location.reload();
}

function devServer() {
    window.location.href = 'http://localhost:8080';
}

function devtools() {
    //@ts-ignore
    window.ipc.postMessage('devtools');
}

// Scroll to bottom
function logBottom() {
    //@ts-ignore
    logRef.value!.scrollTo(log.value.length);
}

// Get color for level
function levelColor(level: string) {
    return {
        'INFO': 'green',
        'WARN': 'orange',
        'ERROR': 'red',
        'DEBUG': 'blue'
    }[level];
}

const parsed = computed(() => parseLog($1t.info.value.log ?? '', fullLog.value));
const log = computed(() => parsed.value.filter(entry => filterLevels.value.includes(entry.level)));

onMounted(() => {
    $1t.send('getLog');
});

</script>

<style lang='scss' scoped>
.dev-tools-card {
    min-width: 900px;
}

</style>
