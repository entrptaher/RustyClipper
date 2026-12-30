# Rendering and batch performance

On Apple silicon, RustyClipper spent roughly half as much CPU time painting its animated icon and drop zone after we changed the software renderer. It now reads each RGBA sample once, skips interpolation on transparent pixels, and skips sections of the ripple surface outside the waves.

| CPU raster work per frame | Before | After |
|---|---:|---:|
| Floating icon, 152 × 152 | 366.0 µs | 172.0 µs |
| Drop zone, 288 × 152 | 280.5 µs | 138.7 µs |

All 1,152 reference frames matched byte for byte. Run `sh tests/check-motion.sh` with the locked dependencies available to repeat the test. It compares the current tree against commit 8f27730. Each median covers 12 timed rounds of 240 frames in alternating order. These times exclude GPU presentation, event delivery and layout. They do not measure displayed FPS.

## Browser batches

The [browser edition](../web/README.md#batch-performance) can now encode two small images at once. Generated WebP batches took 38% and 46% less time on a local Chromium run. Both ZIPs matched the serial results byte for byte. Videos and large images still run sequentially.

## Comparing the desktop apps

[See the matched tests against BloodyClipper](https://github.com/entrptaher/BloodyClipper/tree/main/docs/native-race). Both file-mode entry points used Balanced with a combined 2 MB limit and the same MediaWorker. These runs bypass the animation code above. The [WebAssembly experiment](https://github.com/entrptaher/BloodyClipper/tree/main/docs/queue-wasm) measures selection changes on a 64-row queue.
