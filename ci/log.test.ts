import assert from 'node:assert/strict';
import test from 'node:test';
import { parseLog } from '../client/src/scripts/log.ts';

const ts = '2026-11-30 06:00:00';
test('empty and partial headers cannot crash the log dialog', () => {
    for (const raw of ['', '\n', 'part of an earlier message\n', '2026-11-30 06:00:00 [DEBUG']) {
        assert.deepEqual(parseLog(raw, false), []);
    }
});

test('current session retains its banner, all supported levels and multiline messages', () => {
    const raw = [
        `${ts} [WARN] old: previous session`,
        `${ts} [INFO] app: `, '', 'Starting OneTagger v2.6', '',
        `${ts} [DEBUG] net: sent`, `${ts} [DEBUG] net: sent`, `${ts} [WARN] net: sent`,
        `${ts} [WARN] other: sent`, `${ts} [ERROR] app: failed`, 'WARN is continuation text', ''
    ].join('\r\n');
    const entries = parseLog(raw, false);
    assert.deepEqual(entries.map(e => [e.level, e.module, e.count]), [
        ['INFO', 'app', 1], ['DEBUG', 'net', 2], ['WARN', 'net', 1], ['WARN', 'other', 1], ['ERROR', 'app', 1]
    ]);
    assert.equal(entries[0].line, '\n\nStarting OneTagger v2.6\n');
    assert.equal(entries.at(-1)?.line, 'failed\nWARN is continuation text');
    assert.equal(parseLog(raw, true).length, entries.length + 1);
});
