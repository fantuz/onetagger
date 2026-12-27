// Keep the table's metadata snapshot separate from a selected editor.
export function copyEditorFields(artists: readonly string[], diskGenres: readonly string[], tags: Record<string, readonly string[]>) {
    return {
        artists: [...artists],
        genres: [...diskGenres],
        tags: Object.fromEntries(Object.entries(tags).map(([name, values]) => [name, [...values]])),
    };
}
