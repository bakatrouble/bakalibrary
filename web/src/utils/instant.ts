// One instant as the pages show it. The API sends RFC 3339; an unparseable
// value is shown as the server spelled it rather than as "Invalid Date".

const FORMAT = new Intl.DateTimeFormat(undefined, {
    dateStyle: 'short',
    timeStyle: 'medium',
});

/** Format one RFC 3339 instant, or the same text when it does not parse. */
export function formatInstant(value: string | undefined): string {
    if (value === undefined || value.length === 0) {
        return '';
    }
    const instant = new Date(value);
    return Number.isNaN(instant.getTime()) ? value : FORMAT.format(instant);
}
