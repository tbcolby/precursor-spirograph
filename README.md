# precursor-spirograph

Hypotrochoid and epitrochoid curves for [Precursor](https://precursor.dev), drawn by the toy itself: a toothed wheel rolls round a toothed ring and carries a pen.

## Features

- A ring (10 to 200), a wheel rolling inside it (5 up to the ring less 5) or outside it (5 up to the ring), and a pen (5 to 100 from the wheel's centre), all in steps of 5. In mathematical terms: hypotrochoids and epitrochoids.
- **You see how it works.** Teeth mesh, the wheel turns, the pen starts slowly and then hurries.
- **Ink.** A finished curve is filled wherever the line has gone round an odd number of times, which turns loops into petals and checks. F shows the bare line.
- **Drawing over it.** Space leaves the drawing on the paper and starts another on top. Where two overlap, dark turns light: the same wheel with the pen one hole further in makes a ribbon out of every line.
- Thirteen to begin with: Dahlia, Daisy, Sunflower, Lace, Wreath, Globe, Seven Loops, Five-Point Star, Limaçon, Cardioid, Nephroid, Astroid, Deltoid.
- Left alone it draws by itself: each of the thirteen, then the same one again over it with the pen moved. The words go away until a key is pressed. After about a quarter of an hour everything rests to save the battery.
- Integer maths only (shared Q16.16 sine table from `precursor-appkit-core`). Only dots that changed are painted.

## How the curve is computed

With `g = gcd(R, r)`, the curve closes after `r/g` turns of the rolling circle. The app parametrises one full closed curve over a single turn `u` and uses whole-number multiples of `u` as the angles (`r/g` and `R/g -/+ r/g`), so there is no fixed-point ratio to truncate and every curve is complete (an earlier version capped the turns and left 179 of 780 combinations open). Points are computed from the index on demand; segment count is between 256 and 6144 and grows with the number of lobes so segments stay short. The scale and pen sizes are computed once in Q16.16 and shifted to pixels at the end.

## Keys

| Keys | |
|---|---|
| Up/Down | wheel |
| Left/Right | pen |
| , and . | ring |
| O | wheel inside or outside the ring |
| Enter | finish at once; when finished, draw it again |
| N, P | next and last of the thirteen |
| Space | keep this drawing and draw another over it |
| C | clean sheet |
| F | ink or bare line |
| Backspace or F4 | leave |

Lowering the ring takes the wheel with it, so there is never an impossible setting. The menu key (centre of the D-pad) is consumed by Xous and never reaches the app.

## Storage

None. Nothing is saved.

## Limitations

- Not tested on a real device. Checked with the Xous image in an emulator, clippy, lint and host tests; `capture.py` has not been run.
- A second drawing is drawn at the scale of the first when it fits, otherwise at its own.
- With drawings on the paper the wheel is harder to see, because it is drawn in reverse over them.

## Building

```bash
bin/integrate --xous-root ~/xous-core --grade ~/Dev/precursor/precursor-spirograph
```

Host tests alone: `cd core && cargo test`.

## Layout

```
core/src/lib.rs      settings, the thirteen, Curve (points on demand)
core/src/machine.rs  ring, wheel, teeth, scale
core/src/raster.rs   one-bit picture, filling, what is different between two
core/src/model.rs    pen, paper, the show, keys
core/src/tests.rs    f64 reference, closure over every setting, meshing teeth, layers, keys
src/main.rs          GAM registration, pump control (foreground and animating only)
src/app.rs           drawing
capture.py           Renode capture sequence (not yet run)
```

## Author

Tyler Colby, [Colby's Data Movers, LLC](https://colbysdatamovers.com). Licensed under the Apache License, Version 2.0 (see [LICENSE](LICENSE)).
