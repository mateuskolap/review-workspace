import { COHESION, GLOW, GLOW_SMALL } from '@/components/liquid-glass/engine';
import type { GlassOptics } from '@/components/liquid-glass/glass-layer';

/*
 * The panel's one glass, tuned down from the kit's: the motion is all there (the swell, the press, the pull, the
 * droplet, the lens), but at rest a control is a flat capsule in the palette's own colour. Every control shares these
 * values, so no control stands out from the others or from the lists and cards around it.
 */

/** Buttons, groups, and fields: tinted glass, whose fill and hairline come from the `control` utility in app.css. */
export const controlGlass: GlassOptics = {
    light: 0.2,
    rim: 0.2,
    inner: 0,
    reflection: 0.15,
    caustic: 0,
    fresnel: 0.1,
    shadow: 0.35,
    shadowSoftness: 0.6,
    shadowOffset: 0.5,
    // It would lean the faint light of every glass on the page towards the pointer, drawing them all as it moves.
    cursorLight: false,
};

/** Toasts: nearly solid, so the page behind never competes with the text on them. */
export const surfaceGlass = {
    tint: 0.95,
    blur: 16,
    optics: {
        tintColor: 'var(--raised)',
        borderColor: 'var(--fg)',
        borderAlpha: 0.12,
        borderWidth: 0.75,
        frostMix: 1,
        refraction: 0.4,
        dark: { tint: 0.95, tintColor: 'var(--raised)', borderColor: 'var(--fg)', borderAlpha: 0.18 },
    } satisfies GlassOptics,
};

// The flash of a press is not one of the optics: the kit keeps it in these objects, which it reads on every frame. At
// its own strength it turns a flat capsule almost white in the dark theme.
GLOW.amount = 0.9;
GLOW_SMALL.amount = 0.9;

// Buttons closer than 6px melt into one body, whatever they sit on: a field of a dialog melted into the button of the
// page right behind it, and lost a piece of its edge. The panel keeps its controls further apart than that anyway.
COHESION.on = false;
