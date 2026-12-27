import assert from 'node:assert/strict';
import test from 'node:test';
import { QuickTagList } from '../client/src/scripts/quicktaglist.ts';

function file(path: string, title = path, artist = 'Same', year?: number) {
    return { path, title, artists: [artist], genres: ['Deep House'], mood: 'Happy',
        energy: 0, year, custom: [['Live']], getAllCustom() { return [{ value: 'A [note]', type: 'note' as const, index: 0 }]; } };
}

test('each append computes keys only for new tracks and merges stable ties', () => {
    let keyReads = 0;
    function counted(path: string, title: string) {
        return { ...file(path), get title() { keyReads++; return title; } };
    }
    const files = [counted('z', 'Z'), counted('b1', 'b')];
    const list = new QuickTagList<(typeof files)[number]>();
    const paths = (descending = false) => list.visible(files, 'title', descending).map(row => row.path);
    assert.deepEqual(paths(), ['b1', 'z']);
    files.push(counted('a', 'a'), counted('b2', 'B'));
    assert.deepEqual(paths(), ['a', 'b1', 'b2', 'z']);
    assert.deepEqual(paths(true), ['z', 'b2', 'b1', 'a']);
    assert.equal(keyReads, 4);
});

test('successive literal searches reuse the custom and note fields', () => {
    let searches = 0;
    const track = { ...file('/x'), getAllCustom() {
        searches++;
        return [{ value: '[needle]', type: 'note' as const, index: 0 }];
    } };
    const files = [track];
    const list = new QuickTagList<typeof track>();
    assert.deepEqual(list.visible(files, 'artist', false), files);
    assert.equal(searches, 0);
    for (const query of ['[', 'NEEDLE', 'deep house', 'HAPPY', '/X']) {
        assert.deepEqual(list.visible(files, 'artist', false, query), files);
    }
    assert.deepEqual(list.visible(files, 'artist', false, 'no result'), []);
    assert.equal(searches, 1);
});

test('a saved replacement, reload or new sort field sees the current metadata', () => {
    const files = [file('old', 'Zulu', 'z', 2020), file('untitled', '', 'a')];
    const list = new QuickTagList<(typeof files)[number]>();
    assert.deepEqual(list.visible(files, 'title', false, 'zulu'), [files[0]]);
    files[0] = file('old', 'Alpha', '0', 1999);
    list.invalidate();
    assert.deepEqual(list.visible(files, 'title', false, 'zulu'), []);
    assert.deepEqual(list.visible(files, 'title', false, 'alpha'), [files[0]]);
    assert.deepEqual(list.visible(files, 'artist', false), files);
    assert.deepEqual(list.visible(files, 'year', false), [files[1], files[0]]);
    const replacement = [file('new', 'Beta')];
    assert.deepEqual(list.visible(replacement, 'year', false), replacement);
});
