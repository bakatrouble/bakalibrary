// Errors shown to the viewer get one console line tagged with their source,
// so a screenshot of the console is enough to find what the page reported.
// There is no tracing provider in this app yet; the product prefix is the
// stable part of the line.
const PREFIX = '[bakalibrary]';

/**
 * Record an error a page shows to the viewer. Returns the line it logged.
 */
export function reportUiError(source: string, message: string): string {
    const line = `${PREFIX} ${source}: ${message}`;
    console.error(line);
    return line;
}
