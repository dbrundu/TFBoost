# Configuration files

The GUI writes one file per run, in the libconfig format the programs read:

| Page | Program | File |
|---|---|---|
| Analysis | `analysis_tbb` | `configuration.cfg` |
| Deconvolution | `deconvolution_tbb` | `deconvolution.cfg` |
| Resampling | `resampling_tbb` | `resampling.cfg` |
| 3D diamond | `3Ddiamond_tbb` | `3Ddiamond.cfg` |

The code that writes them is `AnalysisForm::config` in
[`domain/src/analysis.rs`](../../gui/crates/domain/src/analysis.rs) and the
three `config` functions in
[`domain/src/tools.rs`](../../gui/crates/domain/src/tools.rs). Tests compare
the keys with the C++ sources.

To use a file from the GUI by hand, note that `OutputDirectory` is `../`,
relative to where the program starts, and that `plots/` and `data/` must exist
there.

## What to know about the programs

How the C++ programs treat what the file says. Found while building the GUI;
the ones that were bugs are fixed and listed [below](#fixed-on-25-december-2026).

### All programs

- **A failed program** prints `[EXIT:] …` and ends with status 1. The GUI shows
  that message.
- **Numbers are converted**: `dT = 1` is as good as `dT = 1.0`. The GUI writes
  the exact types anyway, so its files also work with older builds.
- **Transfer functions longer than half the window are cut.** Hydra samples a
  kernel up to `Nsamples / 2`. Choose `Nsamples` at least twice as long as the
  transfer function.

### Analysis

- **Times in the input files are ignored.** Samples are taken to be `dT` apart.
  The preview says when the file disagrees.
- **`Nsamples` is rounded up** to a power of two. The GUI says so.
- **`IdxConvtoSave` counts from 1.** 0 means "never", so the summary plot of
  the first event needs 1.
- **`ADCmax` only sets the step** (`(max − min) / 2^bits`). Higher voltages are
  not clipped.
- **The noise RMS** is measured on the samples before the signal. With
  `offset = 0` there are none, and the value is −1, "not measured". The GUI
  recommends an offset.
- **A threshold that isn't reached** gives −1 too. Values of −1 are printed but
  not added to the histograms.
- **Noise files**: values are in mV, and there must be one file per event.
- **The order of the files** is the one the file system returns, so "at most 40
  events" is not the first 40 by name.

### Deconvolution and resampling

- `scale_factor` multiplies the output signal in the deconvolution, and every
  signal in the resampling.
- Resampling writes to a folder inside its input folder. The GUI gives it a
  folder of links instead, so your folder stays as it is.

### 3D diamond

- With arbitrary tracks, an electrode below 500 Ω counts as ideal: its transfer
  function is a delta at sample 1000. The other transfer functions start there
  too, so the currents of all the steps stay aligned.

## Fixed on 25 December 2026

Results from before may be wrong where this table says so.

| Program | Problem | Effect on earlier results |
|---|---|---|
| All | The spline read one point past the end of its data | Analysis: in about half of the runs, every event after the first was NaN or skipped. Visible in the output |
| Analysis | A transfer function **read from a file** was extrapolated to negative times, and its first line was lost | Wrong, up to 50 times too large in the tests, unless the file started with a stretch of zeros |
| Analysis | A signal below the leading-edge threshold got a random value from memory | Random entries in the leading-edge histograms |
| Analysis with the low-pass filter on the noise only, white noise | The filter worked on an empty array | No noise was added at all |
| Analysis with the low-pass filter on the noise only, red noise | The number of samples isn't a power of two there, and the time axis was stretched | Filtered noise too large (46% in the test) |
| Analysis | A failed fit was recorded as a slope of −1e-6 | Spurious entries near zero in the dV/dt histograms |
| Analysis | The noise RMS assumed `dT` = 1 ps | Wrong with a smaller `dT`, because the signal was included |
| Deconvolution | The same stretching, when `Nsamples` wasn't a power of two | Wrong (48% in the test) |
| Deconvolution with the filter | The filter used the wrong time axis, and order 1 was undefined at t = 0 | Wrong at every order tried; all NaN at order 1 |
| Deconvolution, resampling | `scale_factor` was ignored | Not scaled |
| 3D diamond, arbitrary tracks | Needed a `delta.txt` that isn't in the repository | None: it always stopped |
| 3D diamond, arbitrary tracks | The transfer functions of the earlier steps were mixed into the later ones, and a step in which electrons or holes left no charge was dropped | Wrong with more than one step (26–65% in the tests), if you had a `delta.txt` |
| 3D diamond, parallel tracks | With `Rn ≠ Rp`, the holes got the electrons' transfer function | Wrong (45% in the test) |
| All | Errors ended with status 0; short lines and missing noise files crashed; an absolute `OutputDirectory` was created in the wrong place | None |
