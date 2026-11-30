<template>
<div dir="ltr">
    <div class="row items-center justify-between q-pr-lg">
        <span class="q-pr-sm monospace q-pb-xs">{{duration(displayPosition * player.duration)}}</span>

        <div
            ref="waveform"
            class="waveform"
            @mousemove="onHover"
            @mouseleave="clearHover"
            @click="seek"
            :style="waveformStyle"
        ><span class="wavefont" aria-hidden="true">{{glyphs}}</span></div>

        <span class="q-pl-sm monospace q-pb-xs">{{duration(player.duration)}}</span>
    </div>
</div>
</template>

<script lang="ts" setup>
import { computed, onUnmounted, ref } from 'vue';
import { get1t } from '../scripts/onetagger';

const $1t = get1t();
const player = $1t.player;
const waveform = ref<HTMLElement>();
const hoverPosition = ref<number>();
const playPosition = computed(() => Math.max(0, Math.min(1, player.value.position / player.value.duration)));
const displayPosition = computed(() => hoverPosition.value ?? playPosition.value);
const glyphs = computed(() => player.value.waveform.map(wave =>
    String.fromCharCode(0x100 + Math.min(Math.round((wave + 0.05) * 100), 100))
).join(''));

const waveformStyle = computed(() => ({
    '--wave-low': Math.min(playPosition.value, displayPosition.value) * 100 + '%',
    '--wave-high': Math.max(playPosition.value, displayPosition.value) * 100 + '%',
    '--wave-preview': ($1t.settings.value.primaryColor ?? '#00d2bf').slice(0, 7) + '70',
}));

function waveOffset(clientX: number) {
    const bounds = waveform.value?.getBoundingClientRect();
    if (!bounds?.width) return;
    return Math.max(0, Math.min(1, (clientX - bounds.left) / bounds.width));
}

let hoverFrame: number | undefined;
let hoverX = 0;
function onHover(event: MouseEvent) {
    hoverX = event.clientX;
    if (hoverFrame !== undefined) return;
    hoverFrame = requestAnimationFrame(() => {
        hoverFrame = undefined;
        hoverPosition.value = waveOffset(hoverX);
    });
}

function clearHover() {
    if (hoverFrame !== undefined) cancelAnimationFrame(hoverFrame);
    hoverFrame = undefined;
    hoverPosition.value = undefined;
}
onUnmounted(clearHover);

function seek(event: MouseEvent) {
    const offset = waveOffset(event.clientX);
    if (offset !== undefined) player.value.seek(Math.round(offset * player.value.duration));
}

function duration(milliseconds: number) {
    const seconds = Math.round(milliseconds / 1000);
    return `${Math.floor(seconds / 60)}:${(seconds % 60).toString().padStart(2, '0')}`;
}
</script>

<style>
.waveform {
    /* rtl:ignore */
    background-image: linear-gradient(to right,
        var(--q-primary) var(--wave-low), var(--wave-preview) var(--wave-low),
        var(--wave-preview) var(--wave-high), #3a3c3c var(--wave-high));
    background-clip: text;
    color: transparent;
    -webkit-background-clip: text;
    -webkit-text-fill-color: transparent;
    cursor: pointer;
    white-space: nowrap;
}

.wavefont {
    font-family: wavefont, blank !important;
    font-variation-settings: 'wdth' var(--waveform-wave), 'algn' 0.5, 'radi' 30;
    font-size: 40px;
    letter-spacing: 2px;
}
</style>
