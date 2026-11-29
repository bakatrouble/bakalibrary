// Badge colours by type: a fixed colour for the known library, file and
// provider kinds, and a stable colour for anything else, so one type always
// shows the same colour.

/** The colours a type badge can take, besides neutral. */
export const TYPE_COLORS = ['primary', 'secondary', 'info', 'success', 'warning', 'error'] as const;

export type TypeColor = (typeof TYPE_COLORS)[number] | 'neutral';

const FIXED: Record<string, TypeColor> = {
    dir: 'neutral',
    symlink: 'primary',
    nfo: 'secondary',
    image: 'info',
    video: 'primary',
    subtitle: 'success',
    audio: 'warning',
    font: 'info',
    anilist: 'primary',
    tmdb: 'info',
};

/** A stable colour for a type name, from the fixed table or its characters. */
export function typeColor(name: string): TypeColor {
    const fixed = FIXED[name];
    if (fixed !== undefined) {
        return fixed;
    }
    let hash = 0;
    for (const character of name) {
        hash = (hash * 31 + character.charCodeAt(0)) >>> 0;
    }
    return TYPE_COLORS[hash % TYPE_COLORS.length];
}
