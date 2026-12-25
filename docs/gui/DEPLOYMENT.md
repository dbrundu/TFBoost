# Building and running

## With the launcher

```bash
./start.sh --gui                 # input signals from ./data/input
./start.sh --gui -i ~/signals    # or from another folder
./start.sh --gui --rebuild       # after changes to the C++ code
TFB_GUI_PORT=9000 ./start.sh --gui
```

This builds two images if needed, starts the GUI at <http://127.0.0.1:8430>,
and stops it with Ctrl+C. `tfboost` holds ROOT and the C++ programs;
`tfboost-gui` adds the server to it. The first build takes several minutes,
mostly for ROOT and the C++ code. Later starts take seconds.

`--rebuild` matters after updating the repository: an existing `tfboost` image
is reused as it is. The launcher warns when the image is older than the C++
sources.

It needs Podman or Docker, on x86-64 Linux. It was tested with rootless Podman,
not with Docker.

## As a service

The [Quadlet unit](../../gui/deploy/tfboost-gui.container) lets systemd run
the GUI for your user, with a health check:

```bash
podman build -f install/Dockerfile -t tfboost .
podman build -f gui/deploy/Containerfile -t tfboost-gui gui

mkdir -p ~/.config/containers/systemd
cp gui/deploy/tfboost-gui.container ~/.config/containers/systemd/
# Set your data folder in the copy, in both lines.
systemctl --user daemon-reload
systemctl --user start tfboost-gui
```

To start it at boot, without logging in: `loginctl enable-linger`.

## Folders

| In the container | On your machine | Access |
|---|---|---|
| `/data` | `./data` | read; results are written to `results/` |
| `/data/input` | `./data/input`, or `-i DIR` | read |
| `/opt/TFBoost/examples` | in the image | read |

A link in the data folder works only if its target is in there too: the
container can't see anything else.

## Settings

Environment variables, or the options `tfboost-gui --help` lists:

| Variable | Default in the image | |
|---|---|---|
| `TFBOOST_DATA_DIR` | `/data` | input signals and results |
| `TFBOOST_EXAMPLES_DIR` | `/opt/TFBoost/examples` | example signals |
| `TFBOOST_BIN_DIR` | `/opt/TFBoost/build` | the C++ programs |
| `TFBOOST_BACKEND` | `tbb` | `tbb`, `omp`, `cpp` or `cuda`; the image has `tbb` |
| `TFBOOST_HOST_DATA_DIR` | | the data folder's path on your machine, for display |
| `TFBOOST_ALLOWED_HOSTS` | | more names the GUI answers to, separated by commas |
| `LEPTOS_SITE_ADDR` | `0.0.0.0:8430` | address inside the container |
| `RUST_LOG` | `info` | detail of the server's log |

## Without a container

Build the C++ programs first (see the [README](../../README.md)), so that
`build/` has the four `_tbb` programs. Then, with Rust and
[cargo-leptos](https://github.com/leptos-rs/cargo-leptos):

```bash
cd gui
cargo leptos watch      # http://127.0.0.1:8430, rebuilds on changes
```

It uses `../data`, `../examples` and `../build`.

## Updating the build tools

[`deploy/Containerfile`](../../gui/deploy/Containerfile) downloads
`wasm-bindgen` and `wasm-opt` and checks their SHA-256 digests. The
`wasm-bindgen` version must equal the one in `Cargo.lock`. After changing a
version, change its digest too.

## Problems

- **"Image is older than the C++ sources"**: run with `--rebuild`.
- **Results that are not numbers (NaN), or most events skipped, differently each
  time**: a bug fixed on 25 December 2026. Run with `--rebuild`.
- **Port in use**: set `TFB_GUI_PORT`.
- **"Forbidden"**: the address in the browser isn't `127.0.0.1` or
  `localhost`. Add the name to `TFBOOST_ALLOWED_HOSTS`.
