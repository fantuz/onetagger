<template>
<div dir="ltr">
    <div class="row items-center justify-between q-pr-lg">
        <span class="q-pr-sm monospace q-pb-xs">{{duration(displayPosition * player.duration)}}</span>

        <div
            ref="waveform"
            class="waveform"
            role="slider"
            :tabindex="canSeek ? 0 : undefined"
            :aria-disabled="!canSeek"
            :aria-label="t('quicktag.seek')"
            aria-valuemin="0"
            :aria-valuemax="player.duration / 1000"
            :aria-valuenow="position / 1000"
            :aria-valuetext="spokenPosition"
            @keydown="seekWithKeyboard"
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
import { useI18n } from 'vue-i18n';
import { get1t } from '../scripts/onetagger';

const { t, locale } = useI18n({ useScope: 'global' });
const $1t = get1t();
const player = $1t.player;
const waveform = ref<HTMLElement>();
const hoverPosition = ref<number>();
const canSeek = computed(() => Boolean(player.value.path) && player.value.duration > 1);
const position = computed(() => Math.max(0, Math.min(player.value.position, player.value.duration)));
const playPosition = computed(() => position.value / player.value.duration);
const spokenUnits = computed(() => ({
    minutes: new Intl.NumberFormat(locale.value, {style: 'unit', unit: 'minute', unitDisplay: 'long'}),
    seconds: new Intl.NumberFormat(locale.value, {style: 'unit', unit: 'second', unitDisplay: 'long'}),
}));
const elapsedSeconds = computed(() => Math.round(position.value / 1000));
const spokenPosition = computed(() => {
    const seconds = elapsedSeconds.value;
    const tail = spokenUnits.value.seconds.format(seconds % 60);
    return seconds < 60 ? tail : spokenUnits.value.minutes.format(Math.floor(seconds / 60)) + ', ' + tail;
});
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
    if (!canSeek.value) return;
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
    if (!canSeek.value) return;
    const offset = waveOffset(event.clientX);
    if (offset !== undefined) player.value.seek(Math.round(offset * player.value.duration));
}

function seekWithKeyboard(event: KeyboardEvent) {
    if (!canSeek.value || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    let target = position.value;
    switch (event.key) {
        case 'ArrowLeft': case 'ArrowDown': target -= 1000; break;
        case 'ArrowRight': case 'ArrowUp': target += 1000; break;
        case 'PageDown': target -= 10000; break;
        case 'PageUp': target += 10000; break;
        case 'Home': target = 0; break;
        case 'End': target = player.value.duration; break;
        default: return;
    }
    // Consume only slider keys. Quick Tag still receives play, save and tag shortcuts.
    event.preventDefault();
    event.stopPropagation();
    clearHover();
    player.value.seek(target);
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

.waveform:focus-visible {
    outline: 2px solid var(--q-primary);
    outline-offset: 2px;
}

.waveform[aria-disabled="true"] {
    cursor: default;
}

.wavefont {
    font-family: wavefont, blank !important;
    font-variation-settings: 'wdth' var(--waveform-wave), 'algn' 0.5, 'radi' 30;
    font-size: 40px;
    letter-spacing: 2px;
}
</style>
