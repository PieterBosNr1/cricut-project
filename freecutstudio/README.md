# Freecut Studio

A desktop app (Rust + [egui](https://github.com/emilk/egui)) to design and cut on a Cricut Personal running the Freecut firmware. It is a friendlier front end than [`../cricut-python/cricut.py`](../cricut-python/cricut.py); the job logic (ordering, overcut, simplifying, streaming) is ported from there.

## Run

As a Mac app (for Finder, Launchpad and the Dock):

```bash
brew install rustup && rustup default stable   # once, if Rust is not installed
cd freecutstudio
./make-app.sh --install    # builds "Freecut Studio.app" into ~/Applications
```

Then open *Freecut Studio* from `~/Applications` (or Spotlight) and choose *Options → Keep in Dock* on its Dock icon. Run `./make-app.sh --install` again after changing the code; the Dock icon keeps pointing at the updated app. Without `--install` the app is only built, in `target/release/bundle/`.

The app has App Nap turned off, so a cut keeps running at full speed when the window is in the background. The icon is drawn in [`assets/icon/app-icon.svg`](assets/icon/app-icon.svg); after changing it, rebuild `AppIcon.icns`:

```bash
ICONSET=target/AppIcon.iconset cargo test render_iconset -- --ignored
iconutil -c icns target/AppIcon.iconset -o assets/icon/AppIcon.icns
```

For development, `cargo run --release` starts it straight from the terminal.

## Studio

- **Import SVG files** with the button or by dropping them on the window. Curves, transforms, `<use>` and units are handled by [usvg](https://github.com/linebender/resvg); text is turned into outlines with your system fonts. Bitmaps are skipped (trace them first).
- **Positions are kept.** A file keeps its place on its SVG page when that fits on the mat, so a cut file and a score file drawn on the same page line up. Otherwise the imported files are moved (and scaled down if needed) together, as one group.
- **Layers** are done in the order of the list, top first. Each layer has a tool (cut or score), a material, an overcut, and an optional *pause before* (blade up at the start point, then wait: change the blade depth and press Continue). New score layers go above the cut layers: score while the paper is still whole. Files named `…score…` or `…fold…` land on the score layer, `…cut…` on the cut layer.
- **Items** can be moved (drag, arrow keys), resized with a locked aspect ratio, turned a quarter, mirrored and moved to another layer.
- **Copy and paste** (⌘C, ⌘X, ⌘V, ⌘D to duplicate): paste goes onto the selected layer. On a different layer it lands exactly in place, so a shape copied from the cut layer to the score layer lines up; on the same layer each paste moves 5 mm. Cut + paste moves a shape to another layer without moving it on the mat. Pasting SVG code copied from another program imports it.
- **Optimized for the cutter.** Every import is cleaned up without changing how it looks: open pieces that meet are joined (fewer blade lifts), duplicate outlines (fill + stroke) and specks are removed, and points closer than the *smoothing* distance (default 0.05 mm, far below the blade width) to a straight line are left out. The item panel shows how many points and paths were saved.

## Projects

*File → New / Open… / Save / Save as…* (⌘N, ⌘O, ⌘S, ⇧⌘S). You can also drop a `.freecut` file on the window. The title bar shows the project name and "• unsaved" when there are changes; closing the window, opening another project or starting a new one asks to save first.

A project is a `.freecut` file with plain JSON in it ([`projects/snowman-card.freecut`](projects/snowman-card.freecut) is an example):

- `layers`: name, tool (`Cut`/`Score`), material, visible, pause before, overcut, colour; in cutting order
- `items`: name, layer, position on the mat in mm (`u` from the left edge, `v` from the top), `scale`, `turns` (quarter turns clockwise), `mirror`, the `optimize` settings, and `outlines`: the shape as imported, in mm with its top left at (0, 0), before scaling and optimizing, so those settings can still be changed later. One outline per line.
- `materials`: copies of the materials the layers use. When a project is opened, materials are matched to your library by name; ones your library doesn't have are added to it, and a note in the log says when a material in your library differs from the one in the project.
- `format` and `version`, so a future version of the app can read old files (and an old app refuses newer ones with a clear message).

Outlines are rounded to 1 µm on import, so a saved and reopened project gives exactly the same commands for the cutter. Saving writes to a temporary file first and then replaces the project, so a failed save never leaves a half-written file.

## Shape library

*⭐ Shapes…* in the studio opens 100 ready-made shapes in 12 categories (basic shapes, love & party, nature, sky & weather, animals, food, holidays, home & travel, hobbies, fun, sports, signs), with search. Pick a size, click a shape, and it is added to the selected layer in the first free spot near the blade. The previews show the outlines as the blade will cut them.

The shapes are the *fill* style of [Phosphor Icons](https://phosphoricons.com) (MIT licence, see [`assets/shapes/LICENSE`](assets/shapes/LICENSE)): solid silhouettes, so the cutter cuts out a shape rather than slicing along a centre line. Icons with very thin strokes or tiny details were left out because they don't cut well. `src/library_data.rs` lists them; the SVGs are compiled into the app.

To check them by eye: `CONTACT_SHEET=/tmp/sheet.svg cargo test contact_sheet -- --ignored` writes every shape as cut lines.

## Test bench

Simple shapes (square, rectangle with rounded corners, circle, polygon, star) for trying out a material. Settings start from a material; change them and *Save to cut/score* to store what worked.

A **pressure ladder** adds nested squares, each 10 mm smaller and cut with more pressure than the one around it (the method from step 9 of [FLASHING-WITH-ARDUINO.md](../cricut-python/FLASHING-WITH-ARDUINO.md)). Inner squares are cut first. The first square that comes out cleanly gives the setting. A shape can also have its own pressure.

## Materials

*Materials…* opens the library: per material the blade dial setting and the pressure, speed and passes for cutting and for scoring, each marked as tested or not, plus notes. It starts with the settings measured on this machine (cardstock 0.3 mm: blade 6, pressure 150) and is saved as JSON in `~/Library/Application Support/Freecut Studio/materials.json` (macOS).

## The machine

The mat is drawn as it lies in front of the machine: the machine is at the top, and the blade head parks at the top right, which is the machine's origin (0, 0). A shape at the top right of the screen is cut at the top right of the mat. Positions in the app are measured from the mat's left and top edges.

Connect, *Cut*, and follow the progress and the blade marker on the mat. *Abort* lifts the blade and returns to the start point. *Save commands…* writes a text file that `cricut.py run` can send too.

### The keypad

The Freecut firmware handles only *load paper*, *unload paper* and *STOP* itself. Every other key is sent to the computer as `# unknown key 2e` (the code is row × 16 + column), and the app listens for those, also when no job runs. *Keypad…* shows the keys laid out like the machine, the overlay keys on the left and the round pad (arrows around CUT, with STOP above it) on the right, live: press a key on the machine and it lights up, click it to give it the name printed on your overlay (names are saved in `keypad.json` next to the materials). Every press also shows up in the log.

The key named **CUT** continues a paused job, so after changing the blade you don't have to walk back to the computer. **STOP** lifts the blade and stops the cut. From Freecut 0.2 on the firmware also reports it (`# stop`): the app then stops sending the rest of the job, lights up STOP in the keypad window and leaves the head where it is. The next job or machine button carries on as normal. With Freecut 0.1 STOP still works on the machine, but the app doesn't hear it and keeps sending. The three dials are never reported.

### The display

With Freecut 0.2 the machine's display (16 characters) shows what is going on: the project name while cutting, *Press CUT to go* when a job is paused, then *Done*, *Stopped* or *Aborted*. Under *Machine* you can also put your own text on it (empty clears it). Accents are dropped (é becomes e), other characters the display can't show are left out. With Freecut 0.1 the display keeps showing the version.

## Code

| file | what |
|---|---|
| `src/app.rs` | the window: modes, connection, job panel, log |
| `src/studio.rs` | layers and imported items, building the plan per layer |
| `src/bench.rs` | the test bench and pressure ladders |
| `src/materials.rs` | the materials library and its window |
| `src/project.rs` | the `.freecut` project file |
| `src/library.rs`, `src/library_data.rs`, `assets/shapes/` | the shape library |
| `src/svgimport.rs` | SVG → outlines in mm, curves flattened within 0.02 mm |
| `src/optimize.rs` | joining, dedup, speck removal and smoothing |
| `src/job.rs` | mat → machine steps, path ordering, overcut, commands, plans of several parts |
| `src/mat.rs` | the mat canvas, selecting and dragging |
| `src/machine.rs` | serial link on a background thread, streaming, pause and resume, listening for keys |
| `src/keypad.rs` | the keypad window: key codes, names, the CUT key |
| `src/shapes.rs` | the test bench shapes |

`cargo test` runs the unit tests, including importing the snowman card from `../cricut-python/designs/snowman`.

Ideas for later: free rotation, a weed border around a design, recent projects.
