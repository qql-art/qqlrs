# Print rendering benchmark

The test renders 12 minted seeds at 9600 × 12000 pixels, equivalent to a
32 × 40 inch print at 300 ppi. The sample includes the three README seeds,
four large-ring stress cases, all three golden images, and two dense pieces.
The mix deliberately stresses wide strokes. The total describes this batch
and should not be used to predict the average speedup across all mints.

## Render time in seconds

| QQL | JS | Rust | Rust with `--chunks 2x4` |
|---|---:|---:|---:|
| #237 | 7.00 | 3.81 | 2.13 |
| #200 | 11.13 | 7.77 | 2.43 |
| #198 | 8.40 | 6.23 | 1.40 |
| #103 | 2.00 | 1.91 | 0.67 |
| #248 | 2.57 | 2.17 | 0.91 |
| #326 | 2.75 | 2.70 | 0.65 |
| #284 | 6.74 | 5.90 | 1.48 |
| #77 | 2.67 | 1.82 | 0.67 |
| #219 | 2.61 | 1.87 | 0.73 |
| #234 | 1.13 | 0.84 | 0.52 |
| #5 | 5.15 | 3.79 | 0.95 |
| #337 | 3.38 | 2.50 | 0.71 |
| **Total** | 55.54 | 41.31 | 13.25 |

## Method

- Apple M4 with 16 GB RAM, macOS arm64, Rust 1.89 release builds. Each
  native run started a new process. The timer started before loading
  the color database and stopped at the final frame callback.
- The JS reference used the [compatibility suite](../compatibility/README.md)
  vendor scripts in headless Chrome 159 with GPU acceleration disabled.
  Each seed ran in a new page after warming up with #219 at width 800.
  Timing included the draw call and a one-pixel readback to flush the canvas.
- Renderers ran serially. Each cell represents one timed run except for
  Rust #103 and #234, where the median of three runs is shown.
  Small differences may be timing noise.
- All 12 Rust images matched between single and eight-chunk runs.
  The JavaScript timing is a performance reference. For pixel comparisons
  with JavaScript, see the [compatibility suite](../compatibility/README.md).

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
