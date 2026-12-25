<h1><img src="logo.png" alt="TFBoost: Transfer Function Booster" width="500"></h1>

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](https://www.gnu.org/licenses/gpl-3.0)
![Version](https://img.shields.io/badge/version-v1.0-brightgreen)
![Issues](https://img.shields.io/github/issues/dbrundu/TFBoost)
[![DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.4265385.svg)](https://doi.org/10.5281/zenodo.4265385)

TFBoost simulates what readout electronics do to a signal, and measures the result. It convolves an input waveform, such as the current of a particle sensor, with the transfer function of an amplifier, adds noise and digitization, and measures timing and amplitude on the output.

It runs on your own machine, from the browser or from the command line. The computation is C++20 on the [HYDRA](https://github.com/MultithreadCorner/Hydra) framework, parallel on multi-core CPUs and on NVIDIA GPUs.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/gui/screenshots/analysis-dark.png">
  <img src="docs/gui/screenshots/analysis-light.png" alt="The Analysis page: the folder with the input signals, a preview of the first one, and the readout with its circuit diagram">
</picture>

<sub>All screenshots show the example signals that come with TFBoost.</sub>

## What it does

- **Readouts**: transimpedance amplifiers with one or two bipolar stages, a MOS charge-sensitive amplifier, an ideal integrator, or any transfer function sampled in a file. The convolution can be switched off, to measure real signals directly.
- **Noise and digitization**: white or red noise, or noise samples from files; sampling in time, ADC resolution, and a low-pass filter.
- **Measurements**: time of arrival with leading edge, constant fraction (CFD) and amplitude- and rise-time compensation (ARC); peak time and voltage; slope and voltage at the thresholds; time over threshold; noise RMS; and the jitter that the electronics adds.
- **Three more programs** prepare signals and transfer functions:

  | Program | From | To |
  |---|---|---|
  | **Deconvolution** | a measured input and output | the transfer function between them |
  | **Resampling** | signals with any time step | signals on a uniform step, as the analysis needs them |
  | **3D diamond** | sensor currents | the same currents after the resistive columns of a 3D diamond detector |

After a run, every measurement has its mean, its standard deviation and a histogram:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/gui/screenshots/measurements-dark.png">
  <img src="docs/gui/screenshots/measurements-light.png" alt="The results of a run: mean, standard deviation and number of events for every measurement, and their histograms">
</picture>

Each event can be looked at on its own, from the input current to the output with its noise:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/gui/screenshots/signals-dark.png">
  <img src="docs/gui/screenshots/signals-light.png" alt="One event of the run: the input current and the noisy output voltage">
</picture>

TFBoost was developed in the TIMESPOT collaboration. With [TCoDe](https://github.com/MultithreadCorner/TCode), which simulates the response of solid-state sensors, it covers the whole path from the charge in the sensor to the output of the electronics.

## Install and run

You need Linux on x86-64 with **Podman** (tested, rootless) or **Docker**. ROOT and everything else is inside the container image.

```bash
git clone https://github.com/dbrundu/TFBoost.git
cd TFBoost
./start.sh --gui
```

Then open <http://127.0.0.1:8430>. `Ctrl+C` in the terminal stops it. The first start downloads ROOT and builds the programs, which takes several minutes; later starts take seconds.

| Command | What it does |
|---|---|
| `./start.sh --gui -i ~/signals` | Use the signals in another folder |
| `./start.sh --gui --rebuild` | Update after a `git pull` |
| `TFB_GUI_PORT=9000 ./start.sh --gui` | Use another port |

The GUI is reachable from your machine only, and makes no requests to other servers. It can also run [as a service](docs/gui/DEPLOYMENT.md#as-a-service) that is always on.

## Your first session

This uses the example signals: 2719 currents of an ideal silicon sensor.

1. **Choose the signals.** On the **Analysis** page, click **Browse… → Examples → input_files/ → Use this folder**. The preview on the right shows the first one.
2. **Choose the readout.** Keep **Dual-stage TIA**. Its gain, time constant and damping update as you change the components. Numbers can be typed as `2e-12` or `2p`; the field shows how it understood them.
3. **Leave some room before the signal.** Set **Empty samples before the signal** to `1000`. The noise RMS is measured there.
4. **Add noise.** Set **Electronic noise** to **Simulated, red**.
5. **Set the threshold.** Under **Measurements**, set **Leading-edge threshold** to `15m`, that is 15 mV: well above the noise, and well below the peak of about 70 mV.
6. **Run.** You can follow the progress, or **Cancel**. It takes some seconds.
7. **Read the results.** **Measurements** has every quantity without noise and with noise, and the **Jitter** between the two. **Signals** shows the input and output of each event. **Configuration** and **Log** have what the program was given and what it printed.
8. **Try something else.** **Edit settings and run again** brings the same settings back. Every run is kept, so you can compare them under **Runs**.

For your own signals, put them in `data/input`: text files, one per event, with time and current in columns. The samples must be one `dT` apart. If they aren't, **Resampling** fixes that.

To use the response of a **real amplifier**, give a measured input and output to **Deconvolution**. Then choose **From file** as the readout in the analysis, and pick the result under **Data → results**.

## Your data

- **Input** is read from `data/input`, or from the folder given with `-i`. It is never changed.
- **Results** go to `data/results`, one folder per run, with the output signals, the plots, the log and the exact configuration file. To delete a run, delete its folder.
- **To repeat a run elsewhere**, download its configuration and give it to the command line, as below.

> If you used TFBoost before 25 December 2026, check [which earlier results may be wrong](docs/gui/CONFIG.md#fixed-on-25-december-2026).

## From the command line

Without `--gui`, the launcher runs the analysis on a configuration file:

```bash
./start.sh                                  # the example: its configuration and signals
./start.sh -c my.cfg                        # your configuration, signals from data/input
./start.sh -c my.cfg -i ./sig -o ./out      # your folders
```

| Option | Meaning |
|---|---|
| `-c FILE` | the configuration; start from [`examples/config.cfg`](examples/config.cfg), where the keys are explained, or from one downloaded from the GUI |
| `-i DIR` | the input signals, by default `data/input` |
| `-o DIR` | the results, by default `data/results` |
| `--rebuild` | build again, after a change to the code |
| `--native` | don't use a container: install the dependencies (Fedora or Debian/Ubuntu) and build in `build/`. ROOT must be there already on Debian/Ubuntu. Chosen by itself when there is no Podman or Docker |

To use the container image without the launcher, or to run the other programs in it, see [install/DOCKER.md](install/DOCKER.md).

## Build by hand

For full control over the toolchain, or for the OpenMP and CUDA backends.

### Dependencies

- A C++20 compiler (recent [GCC](https://gcc.gnu.org/) or Clang) and [CMake](https://cmake.org/) 3.24 or newer.
- [HYDRA](https://github.com/MultithreadCorner/Hydra) 4.x. It is header-only: clone it, there is nothing to build.
- [ROOT](https://root.cern/install/) 6.14 or newer, with its environment loaded (`source <path-to-root>/bin/thisroot.sh`), so that `root-config` is on the `PATH`.
- [libconfig](https://hyperrealm.github.io/libconfig/) 1.5 or newer (C++ bindings), [TCLAP](http://tclap.sourceforge.net/) 1.2.1 or newer, and [FFTW3](http://www.fftw.org/).
- For the parallel backends: TBB, OpenMP (part of GCC), or [CUDA](https://developer.nvidia.com/cuda-toolkit) 10 or newer.

```bash
# Fedora, RHEL
sudo dnf install gcc-c++ cmake libconfig-devel tclap tbb-devel fftw-devel
# Debian, Ubuntu
sudo apt install g++ cmake libconfig++-dev libtclap-dev libtbb-dev libfftw3-dev
```

These are the development packages: CMake needs the headers, not only the libraries.

<details>
<summary>If CMake doesn't find <code>tbb_stddef.h</code></summary>

Recent distributions have oneTBB (2021 or newer), which works but no longer has the old `tbb/tbb_stddef.h` header. The bundled `cmake/FindTBB.cmake` takes care of it; an older or custom TBB finder doesn't.
</details>

### Build and run

```bash
git clone https://github.com/MultithreadCorner/Hydra.git ../Hydra
mkdir build && cd build
cmake -DHYDRA_INCLUDE_DIR=$PWD/../../Hydra ..

make simple_analysis_tbb && ./simple_analysis_tbb      # the example; results in example_results/
make analysis_tbb && ./analysis_tbb                    # reads ../etc/configuration.cfg
```

Every program is built once per backend found: `analysis_tbb`, `analysis_omp`, `analysis_cpp` and `analysis_cuda`. Run them from `build/`, because they look for their configuration in `../etc/`:

| Program | Configuration |
|---|---|
| `analysis` | `etc/configuration.cfg` |
| `deconvolution` | `etc/deconvolution.cfg` |
| `resampling` | `etc/resampling.cfg` |
| `3Ddiamond` | `etc/3Ddiamond.cfg` |
| `simple_analysis` | `examples/config.cfg` |

Set the paths in these files first: those in `etc/` come from the authors' machines.

## Development

- [`tfboost/`](tfboost/) is the header-only library: a functional core (signals, convolution, noise, measurements) with a thin application layer around it.
- [`src/`](src/) has the programs. The code is in the `.inl` files, shared by the CPU and CUDA builds.
- [`gui/`](gui/) is the GUI, in Rust with [Leptos](https://leptos.dev). It writes a configuration file and starts the same programs. [`docs/gui/`](docs/gui/README.md) describes it, and `just check` in `gui/` runs its checks.

## Reporting and contributing

Please report problems and possible bugs as [GitHub issues](https://github.com/dbrundu/TFBoost/issues). To fix a bug or improve the code, open a pull request. For questions about using TFBoost, contact the authors.

## Publications

TFBoost has been developed and used within the TIMESPOT collaboration. If you use it in your work, please cite the reference paper (the first entry below):

- D. Brundu *et al.*, "Modeling of Solid State Detectors Using Advanced Multi-Threading: The TCoDe and TFBoost Simulation Packages", *Frontiers in Physics* (2022). [10.3389/fphy.2022.804752](https://doi.org/10.3389/fphy.2022.804752)
- G. Cossu *et al.*, "Front-end Electronics for Timing with pico-second precision using 3D Trench Silicon Sensors", *Journal of Instrumentation* (2023). [10.1088/1748-0221/18/01/P01039](https://doi.org/10.1088/1748-0221/18/01/P01039)
- F. Borgato *et al.*, "Charged-particle timing with 10 ps accuracy using TimeSPOT 3D trench-type silicon pixels", *Frontiers in Physics* (2023). [10.3389/fphy.2023.1117575](https://doi.org/10.3389/fphy.2023.1117575)
- G. Cossu *et al.*, "Intrinsic timing properties of ideal 3D-trench silicon sensor with fast front-end electronics", *Journal of Instrumentation* (2023). [10.1088/1748-0221/18/07/P07014](https://doi.org/10.1088/1748-0221/18/07/P07014)
- A. Lai *et al.*, "TimeSPOT developments on charged-particle silicon sensors for high intensity 4D-Tracking", *Frontiers in Sensors* (2025). [10.3389/fsens.2025.1619719](https://doi.org/10.3389/fsens.2025.1619719)

## Authors

TFBoost was created by [Davide Brundu](https://github.com/dbrundu) and [Gian Matteo Cossu](https://github.com/gianmatteocossu/TFBoost), within the TIMESPOT collaboration.

## Licence

TFBoost is released under the [GNU General Public License v3](LICENSE). The GUI includes the Inter and JetBrains Mono fonts, under the SIL Open Font License 1.1 ([`gui/public/fonts/`](gui/public/fonts/)).
