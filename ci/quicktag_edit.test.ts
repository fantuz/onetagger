import assert from 'node:assert/strict';
import test from 'node:test';
import { copyEditorFields } from '../client/src/scripts/quicktagedit.ts';

test('editing arrays does not change the library snapshot or a second selected editor', () => {
    const artists = ['Original artist'];
    const diskGenres = ['House'];
    const tags = { 'TXXX:SUBGENRE': ['Deep House'] };
    const first = copyEditorFields(artists, diskGenres, tags);
    const second = copyEditorFields(artists, diskGenres, tags);
    first.artists[0] = 'New artist';
    first.genres.push('Techno');
    first.tags['TXXX:SUBGENRE'].push('Dub');

    assert.deepEqual(artists, ['Original artist']);
    assert.deepEqual(diskGenres, ['House']);
    assert.deepEqual(tags, { 'TXXX:SUBGENRE': ['Deep House'] });
    assert.deepEqual(second, { artists, genres: diskGenres, tags });
});
