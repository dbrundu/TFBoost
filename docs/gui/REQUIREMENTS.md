# Requirements

## Purpose

Run TFBoost without editing files or typing commands. The GUI does two things:
it writes a new `.cfg` file, and it starts the C++ program on it. Everything
else, such as previews, checks and plots, serves those two.

## What it does

**Settings**

- One page per program: analysis, deconvolution, resampling, 3D diamond.
- Seven choices of readout: single-stage, dual-stage and full dual-stage TIA,
  charge-sensitive amplifier, ideal integrator, a transfer function from a
  file, or none (measure the input signals directly).
- Numbers can be typed as `20e-12` or `20p`. The field shows how it was
  understood (`20 ps`).
- Gain, time constant and damping of the circuit update while typing.
- The first signals of the chosen folder are drawn before anything runs, with
  advice when `dT` or the lines to skip don't match the file.
- Problems are shown at their field. The configuration file can be read and
  downloaded before running.

**Runs**

- One run at a time: each program uses every core.
- Progress, live log, and a Cancel button.
- A run that fails says why.
- Every run keeps its settings, configuration, log and results in a folder of
  its own. **Edit settings and run again** starts from any earlier run.

**Results**

- Input and output signals, one event at a time, with a crosshair.
- For the analysis: mean, standard deviation and histogram of every
  measurement, with and without noise, and the jitter.
- TFBoost's own PDF plots and every file, to open or download.

## Left out on purpose

- **Accounts and remote access.** The GUI serves one person on one machine.
- **Uploads.** Signals are read from a folder; copying thousands of files
  through a browser would only be slower.
- **Deleting runs.** They are plain folders in `data/results`.
- **A queue of runs.**
- **Landau fluctuations, the theoretical time of arrival, the time-over-
  threshold correction, and the debug plots.** They are written to the file
  switched off. Edit the downloaded file and use `./start.sh -c` for these.

## Constraints

- Runs in rootless Podman with a read-only root file system and no
  capabilities, reachable from the same machine only.
- Reads only the data folder and the examples; writes only
  `data/results`.
- Makes no requests to other servers. Fonts and icons are included.
- Usable with a keyboard, on a phone-sized screen, and in light and dark mode.
