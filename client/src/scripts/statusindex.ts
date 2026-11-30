export type TrackOutcome = 'ok' | 'partial' | 'deferred' | 'error' | 'skipped';
const rank: Record<TrackOutcome, number> = { ok: 5, partial: 4, deferred: 3, error: 2, skipped: 1 };

export interface StatusGroup<T> {
    path: string;
    state: TrackOutcome;
    attempts: T[];
}

export type StatusFilter = TrackOutcome | 'retry';
type Counts = Record<TrackOutcome, number>;
const blockSize = 128;

function emptyCounts(): Counts {
    return { ok: 0, partial: 0, deferred: 0, error: 0, skipped: 0 };
}

function matchingCount(counts: Counts, filter: StatusFilter) {
    return filter === 'retry' ? counts.partial + counts.deferred : counts[filter];
}

export class StatusIndex<T extends { status: { path: string; status: TrackOutcome } }> {
    rows: StatusGroup<T>[] = [];
    readonly indexByPath = new Map<string, number>();
    readonly blockCounts: Counts[] = [];
    counts = emptyCounts();

    record(attempt: T) {
        const { path, status } = attempt.status;
        const index = this.indexByPath.get(path);
        if (index === undefined) {
            const next = this.rows.length;
            this.indexByPath.set(path, next);
            if (next % blockSize === 0) this.blockCounts.push(emptyCounts());
            this.blockCounts[Math.floor(next / blockSize)][status]++;
            this.counts[status]++;
            this.rows.push({ path, state: status, attempts: [attempt] });
            return;
        }
        const row = this.rows[index];
        row.attempts.push(attempt);
        if (rank[status] > rank[row.state]) {
            const block = this.blockCounts[Math.floor(index / blockSize)];
            block[row.state]--;
            block[status]++;
            this.counts[row.state]--;
            this.counts[status]++;
            row.state = status;
        }
    }

    length(filter?: StatusFilter) {
        return filter ? matchingCount(this.counts, filter) : this.rows.length;
    }

    page(from: number, size: number, filter?: StatusFilter): StatusGroup<T>[] {
        if (!filter) return newestPage(this.rows, from, size);
        const page: StatusGroup<T>[] = [];
        // Jump over whole blocks without touching individual reactive rows.
        for (let b = this.blockCounts.length - 1; b >= 0 && page.length < size; b--) {
            const count = matchingCount(this.blockCounts[b], filter);
            if (from >= count) {
                from -= count;
                continue;
            }
            const start = b * blockSize;
            const end = Math.min(start + blockSize, this.rows.length);
            for (let i = end - 1; i >= start && page.length < size; i--) {
                const row = this.rows[i];
                if (filter === 'retry' ? row.state !== 'partial' && row.state !== 'deferred' : row.state !== filter) continue;
                if (from > 0) from--;
                else page.push(row);
            }
        }
        return page;
    }
}

// The virtual list requests only the visible slice, newest first.
export function newestPage<T>(rows: T[], from: number, size: number): T[] {
    const end = Math.max(0, rows.length - from);
    return rows.slice(Math.max(0, end - size), end).reverse();
}
