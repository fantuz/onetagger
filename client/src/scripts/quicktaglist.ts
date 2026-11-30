import type { QTTrack } from './quicktag';

type ListTrack = Pick<QTTrack, 'title' | 'path' | 'artists' | 'genres' | 'mood' | 'energy' |
    'year' | 'bpm' | 'key' | 'custom' | 'getAllCustom'>;

function sortKey(track: ListTrack, field: string): string | number {
    switch (field) {
        case 'title': return track.title.toLowerCase();
        case 'artist': return track.artists.join(', ').toLowerCase();
        case 'genre': return track.genres.join(', ').toLowerCase();
        case 'mood': return (track.mood ?? '').toLowerCase();
        case 'key': return (track.key ?? '').toLowerCase();
        case 'custom': return String(track.custom);
        case 'energy': return track.energy;
        case 'year': return track.year ?? 0;
        case 'bpm': return track.bpm ?? 0;
        default: return '';
    }
}

type Row<T> = { track: T; key: string | number; search?: string[] };

function compare<T>(a: Row<T>, b: Row<T>) {
    return a.key < b.key ? -1 : a.key > b.key ? 1 : 0;
}

// Only the incoming batch needs sorting. Ties retain the source order.
function merge<T>(sorted: Row<T>[], batch: Row<T>[]) {
    if (!sorted.length) return batch;
    const merged: Row<T>[] = [];
    let i = 0, j = 0;
    while (i < sorted.length && j < batch.length) {
        if (compare(sorted[i], batch[j]) <= 0) merged.push(sorted[i++]);
        else merged.push(batch[j++]);
    }
    while (i < sorted.length) merged.push(sorted[i++]);
    while (j < batch.length) merged.push(batch[j++]);
    return merged;
}

export class QuickTagList<T extends ListTrack> {
    private source?: readonly T[];
    private field = '';
    private ordered: Row<T>[] = [];

    // A successful save replaces an item in the source array.
    invalidate() {
        this.source = undefined;
        this.ordered = [];
    }

    visible(source: readonly T[], field: string, descending: boolean, filter?: string): T[] {
        if (this.source !== source || this.field !== field || source.length < this.ordered.length) {
            this.ordered = [];
            this.source = source;
            this.field = field;
        }
        if (source.length > this.ordered.length) {
            const batch = source.slice(this.ordered.length).map(track => ({ track, key: sortKey(track, field) }));
            batch.sort(compare);
            this.ordered = merge(this.ordered, batch);
        }

        const query = filter?.toLowerCase();
        const result: T[] = [];
        for (const row of this.ordered) {
            if (query) {
                const track = row.track;
                row.search ??= [track.title, track.path, ...track.artists, track.mood ?? '',
                    ...track.genres, ...track.getAllCustom().map(tag => tag.value)].map(value => value.toLowerCase());
                if (!row.search.some(value => value.includes(query))) continue;
            }
            result.push(row.track);
        }
        if (descending) result.reverse();
        return result;
    }
}
