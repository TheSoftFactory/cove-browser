# Native artwork

GPUI draws native buttons, layout, time, text and dialog elements. These PNGs contain only the seeded landscape from `art/scene.js`, the icon paths and the default site marks from `art/icons.js`. The scene uses a 1200 × 900 drawing area scaled by 1.5. Icons are rasterized at 72 × 72 pixels and drawn at the requested point size.

Run `python3 tests/artwork.py "/absolute/path/to/a/verified/Chromium.app"` from the repository root to regenerate these files after changing the original drawings. Review visual changes before committing. The Mac app embeds the local assets at compile time and never runs the export tool.
