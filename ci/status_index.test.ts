import assert from 'node:assert/strict';
import test from 'node:test';
import { newestPage, StatusIndex, type TrackOutcome } from '../client/src/scripts/statusindex.ts';

test('each file occupies one counter as it passes through provider fallbacks', () => {
    const index = new StatusIndex();
    const record = (path: string, status: TrackOutcome) => index.record({ status: { path, status } });
    record('A', 'error');
    record('B', 'skipped');
    record('A', 'deferred');
    record('A', 'partial');
    record('A', 'error');
    assert.deepEqual(index.counts, { ok: 0, partial: 1, deferred: 0, error: 0, skipped: 1 });
    record('A', 'ok');
    record('A', 'deferred');
    assert.deepEqual(index.counts, { ok: 1, partial: 0, deferred: 0, error: 0, skipped: 1 });
    assert.equal(index.rows[0].attempts.length, 6);
});

test('large runs page newest-first without copying or reversing the underlying history', () => {
    const index = new StatusIndex();
    for (let i = 0; i < 40000; i++) index.record({ status: { path: String(i), status: 'ok' } });
    assert.equal(index.counts.ok, 40000);
    assert.deepEqual(newestPage(index.rows, 1, 2).map(row => row.path), ['39998', '39997']);
    assert.deepEqual(newestPage(index.rows, 39999, 20).map(row => row.path), ['0']);
    assert.deepEqual(newestPage(index.rows, 40000, 20), []);
    assert.equal(index.rows[0].path, '0');
});

test('filtered pages preserve newest-first order across provider promotions and block boundaries', () => {
    const index = new StatusIndex();
    const states: TrackOutcome[] = ['error', 'partial', 'deferred', 'ok', 'skipped'];
    for (let i = 0; i < 5000; i++) index.record({ status: { path: String(i), status: states[i % states.length] } });
    for (let i = 0; i < 5000; i += 7) index.record({ status: { path: String(i), status: 'ok' } });
    for (const filter of [...states, 'retry'] as const) {
        const matches = index.rows.filter(row => filter === 'retry'
            ? row.state === 'partial' || row.state === 'deferred' : row.state === filter).reverse();
        assert.equal(index.length(filter), matches.length);
        for (const offset of [0, 99, 128, 550, matches.length - 2, matches.length]) {
            assert.deepEqual(index.page(offset, 44, filter), matches.slice(offset, offset + 44));
        }
    }
});

test('sparse outcomes skip blocks with no matches without reading their rows', () => {
    const index = new StatusIndex();
    for (let i = 0; i < 40000; i++) index.record({ status: { path: String(i), status: i === 1 ? 'error' : 'ok' } });
    let rowReads = 0;
    index.rows = new Proxy(index.rows, { get(target, key, receiver) {
        if (typeof key === 'string' && /^\d+$/.test(key)) rowReads++;
        return Reflect.get(target, key, receiver);
    } });
    assert.deepEqual(index.page(0, 1, 'error').map(row => row.path), ['1']);
    assert.ok(rowReads < 200);
});
