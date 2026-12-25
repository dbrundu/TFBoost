# install/

Files that support getting TFBoost up and running. The easiest entry point is
the [`start.sh`](../start.sh) launcher at the repository root — it uses the
pieces here automatically.

- **[`Dockerfile`](Dockerfile)** — builds a self-contained image from a base that
  already ships ROOT, adds the remaining dependencies (HYDRA, TBB, TCLAP,
  libconfig, FFTW), and compiles the TBB backends. The [GUI](../gui)'s image is
  built on top of it.
- **[`docker-entrypoint.sh`](docker-entrypoint.sh)** — the image entrypoint:
  runs a chosen backend against data mounted at `/data`, or drops to a shell.
- **[`DOCKER.md`](DOCKER.md)** — full guide to building and running the container
  (backends, build options, environment variables).

## Getting started

From the repository root:

```bash
./start.sh            # container if podman/docker is present, else native build
```

If you have `podman` or `docker`, you can also drive the image directly:

```bash
podman build -f install/Dockerfile -t tfboost .
podman run --rm -v "$PWD/data:/data" tfboost          # run the analysis backend
```

To build entirely by hand (installing ROOT and the other dependencies yourself),
see [Build by hand](../README.md#build-by-hand) in the top-level README.
