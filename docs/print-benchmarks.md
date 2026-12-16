# Print rendering benchmark

The test renders 12 minted seeds at 9600 × 12000 pixels, equivalent to a
32 × 40 inch print at 300 ppi. The sample includes the three README seeds,
four large-ring stress cases, all three golden images, and two dense pieces.
The mix deliberately stresses wide strokes. The total describes this batch
and should not be used to predict the average speedup across all mints.

## Render time in seconds

Rust columns use `--chunks 2x4`. The 0.1.0 reference is commit `8648a90`
and the 0.2.0 reference before optimization is `4da1871`.

| QQL | JS | 0.1.0 | 0.2.0 before | 0.2.0 optimized |
|---|---:|---:|---:|---:|
| #237 | 7.00 | 2.25 | 2.18 | 2.13 |
| #200 | 11.13 | 3.04 | 2.78 | 2.43 |
| #198 | 8.40 | 1.84 | 1.65 | 1.40 |
| #103 | 2.00 | 3.41 | 8.74 | 0.67 |
| #248 | 2.57 | 2.03 | 2.51 | 0.91 |
| #326 | 2.75 | 2.94 | 5.06 | 0.65 |
| #284 | 6.74 | 3.30 | 3.53 | 1.48 |
| #77 | 2.67 | 0.76 | 0.74 | 0.67 |
| #219 | 2.61 | 1.00 | 1.02 | 0.73 |
| #234 | 1.13 | 1.88 | 5.70 | 0.52 |
| #5 | 5.15 | 1.28 | 1.11 | 0.95 |
| #337 | 3.38 | 0.97 | 0.87 | 0.71 |
| **Total** | **55.54** | **24.71** | **35.90** | **13.25** |

For the same batch with one chunk, the Rust totals were 90.28, 79.82
and 41.31 seconds respectively. Totals use unrounded measurements.
Including PNG encoding and writing, the eight-chunk 0.2.0 batch went
from 45.48 to 23.04 seconds.

## Method

- Apple M4 with 16 GB RAM, macOS arm64, Rust 1.89 release builds. Each
  native run started a new process. The timer started before loading
  the color database and stopped at the final frame callback.
- The JS reference used the [compatibility suite](../compatibility/README.md)
  vendor scripts in headless Chrome 159 with GPU acceleration disabled.
  Each seed ran in a new page after warming up with #219 at width 800.
  Timing included the draw call and a one-pixel readback to flush the canvas.
- Renderers ran serially. Each cell represents one timed run except for
  optimized #103 and #234, where the median of three runs is shown.
  Small differences may be timing noise.
- The harness checked the raw Rust pixel hashes and compared the encoded
  PNGs byte for byte with the frozen 0.2.0 reference. All 12 matched in
  both single and eight-chunk modes. This checks that optimization preserves
  the renderer's output. JavaScript and 0.1.0 have different rasterization.

## Repeat the native check

From the repository root, run the following command.

```sh
cargo run --locked --release --example print_benchmark
```

The example prints CSV timings for the current checkout and fails if any
pixel differs between the single and eight-chunk renders. It runs the batch
in one process and times color loading and drawing, excluding PNG encoding
and validation. To also check against saved full-size PNGs named by token ID
(e.g. `103.png`), append `-- /path/to/references` to the command.
