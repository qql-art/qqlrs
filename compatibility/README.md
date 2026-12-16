# Minted QQL compatibility suite

Every row in `minted.json` is an Ethereum mainnet seed from the indicated finalized block.
Token IDs are one-based array positions. The fixture is independent of the QQL website and
does not require a network connection on subsequent runs.

## Run

Use Node 22, npm, stable Rust with Cargo, Google Chrome, and a sibling QQL monorepo.
Set `QQL_REPO` to its absolute path if it is not ../qql relative to qqlrs.
The reference uses qql-art/qql at 18d147c8e498f354b04b157889aa4b07aada63c4.
The comparison invokes the default CLI with no special rendering flags.

From this directory:

```sh
npm ci --ignore-scripts
npm test
npm run compare
```

The comparison builds the CLI in `target/compatibility-build` under the
repository root and runs a copy of the executable Cargo reports. The report
records its SHA-256 hash and, when available, the Git commit and whether
the working tree had changes.

Open `../target/render-comparison/index.html` locally. The report uses relative image paths.
The machine-readable file next to it is `report.json`. Rendering hundreds of images
can take several minutes and uses about 2 GB of disk. Use `JOBS=2 npm run compare`
to lower concurrency from the default of five. Avoid concurrent runs in the same checkout.

The JavaScript reference is the monorepo's vendored qql.min.js and p5.min.js in
headless Chrome with GPU acceleration disabled. The canvas is captured as a lossless
PNG before any WebP compression. This tests that specific JS environment, not the
historical token JPEGs or every browser. The native CLI renders with default
settings. The suite compares 800 × 1000 decoded RGBA pixels at full precision.
File metadata and compression choices do not affect the results.

## Check Rust without a browser

After `npm ci --ignore-scripts`, run `npm run native` from this directory.
This is also the CI check. It builds the current CLI, renders each seed
to a temporary PNG and compares the decoded RGBA hash with the reviewed
Rust output in `baseline.json`. It needs neither Chrome nor the monorepo.
Use the full comparison above to evaluate changes against JavaScript.

## Interpreting failures

- `npm run compare` rebuilds and renders **all Rust images**. It exits nonzero on
  missing or invalid renders, new seeds or any changed JS or Rust pixel hash.
  This makes a one-pixel change in either implementation visible even when
  the two implementations already disagree. A changed hash needs investigation,
  including when it is an intentional improvement.
- `npm run compare -- --strict` also fails if any JavaScript and Rust pixels differ.
- `npm run check` re-analyzes the last completed run without rendering again.
  Use `npm run check -- --strict` to check exact equality on that run.
- Cached JS PNGs are keyed by seed, size, reference script hashes, platform,
  architecture, Chrome version and the PNG checksum. Use
  `REFRESH_JS=1 npm run compare` to force a fresh reference. Browser or library
  upgrades may change rasterization. Check which side changed before accepting.
- The report ranks by average absolute differences of 8 × 8 block means in RGB.
  Use peak block error to examine localized differences. These are review aids,
  not pass/fail thresholds. The heatmap emphasizes small errors and may make
  antialiasing look dramatic. Click an image, then press 1 / 2 to flip in place.
- `node review-test.mjs` smoke-tests the report UI in Chrome.

## Maintain the fixtures

Run `npm run snapshot` with curl and network access to include new mints. The script
reads tokenSeed from sequential IDs until the first missing token and checks the
old list is an unchanged prefix. Set ETH_RPC to use another mainnet endpoint.
Review the fixture diff, then rerun the suite.

After reviewing the results, `npm run check -- --record` writes a candidate at
`../target/render-comparison/candidate.json` and still checks the old baseline.
Inspect its diff against baseline.json. Only replace baseline.json if the changes
are accepted. Run `npm run check` again to verify the new baseline. Do not store
the generated PNGs in git.

## Reference results

At block 26639297 on Chrome 159.0.8154.107, macOS arm64, qqlrs 0.2.0
matched 237 of 348 images exactly. Mean absolute RGBA channel error was
0.00001117 on a 0–255 scale. Of the 8,472 differing pixels, 8,156 had a maximum
channel error of one. These measurements apply to the reference environment.
