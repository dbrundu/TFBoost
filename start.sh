#!/usr/bin/env bash
###############################################################################
# TFBoost one-shot launcher.
#
# Clone the repository and run this script. By default it runs the analysis
# backend (CLI) on a configuration file, by whichever route is available:
#
#   1. If podman or docker is present  -> build the container image (once, ROOT
#      and all deps bundled) and run the backend inside it.
#   2. Otherwise                       -> install deps, build TFBoost natively,
#      and run the backend.
#
# Usage:
#   ./start.sh                              example run (bundled config + inputs)
#   ./start.sh -c my.cfg                    run the analysis with your config
#   ./start.sh -c my.cfg -i ./sig -o ./out  ...with custom input/output dirs
#   ./start.sh --gui                        serve the GUI, to use in a browser
#   ./start.sh --gui -i ./sig               ...with your input signals
#
# Options:
#   -c, --configuration FILE   analysis config file (transfer function + params)
#   -i, --input DIR            directory of input signals   (default: ./data/input)
#   -o, --output DIR           directory for results        (default: ./data/results)
#       --gui                  serve the GUI (container only) on port 8430, or on
#                              TFB_GUI_PORT; results go to ./data/results
#       --native               force the native (no-container) route
#       --rebuild              rebuild the container image / re-run the native build
#   -h, --help
#
# In the container the config supplies the transfer function and analysis
# parameters, while the data location comes from --input/--output (mounted in);
# a config's own InputDirectory/OutputDirectory cannot see the host filesystem.
###############################################################################
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$HERE"

IMAGE="${TFB_IMAGE:-tfboost}"
GUI_IMAGE="${TFB_GUI_IMAGE:-tfboost-gui}"
GUI_PORT="${TFB_GUI_PORT:-8430}"
FORCE_NATIVE=0
REBUILD=0
MODE=analysis          # analysis | gui
CONFIG=""
INPUT=""
OUTPUT=""

usage() { sed -n '3,32p' "$0" | sed 's/^# \{0,1\}//'; }
need_val() { [ "$2" -ge 2 ] || { echo "Option $1 needs an argument (try --help)"; exit 2; }; }

while [ $# -gt 0 ]; do
    case "$1" in
        -c|--config|--configuration) need_val "$1" $#; CONFIG="$2"; shift 2 ;;
        -i|--input)                  need_val "$1" $#; INPUT="$2";  shift 2 ;;
        -o|--output)                 need_val "$1" $#; OUTPUT="$2"; shift 2 ;;
        --gui|--web) MODE=gui;       shift ;;
        --native)   FORCE_NATIVE=1;  shift ;;
        --rebuild)  REBUILD=1;       shift ;;
        -h|--help)  usage; exit 0 ;;
        *) echo "Unknown option: $1 (try --help)"; exit 2 ;;
    esac
done

log()  { printf '\033[1;34m[TFBoost]\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m[TFBoost]\033[0m %s\n' "$*" >&2; }
die()  { printf '\033[1;31m[TFBoost]\033[0m %s\n' "$*" >&2; exit 1; }

#------------------------------------------------------------------------------
# Container route
#------------------------------------------------------------------------------
detect_runtime() {
    if command -v podman >/dev/null 2>&1; then echo podman
    elif command -v docker >/dev/null 2>&1; then echo docker
    fi
}

# An image from before the last change to the C++ sources still runs, but with
# the old programs. Say so instead of leaving the user to find out. The dates of
# the files tell it also for changes that aren't committed.
warn_if_image_is_old() {
    local rt="$1" built changed
    built="$("$rt" image inspect --format '{{json .Created}}' "$IMAGE" 2>/dev/null | tr -d '"')"
    built="$(date -d "$built" +%s 2>/dev/null)" || return 0
    changed="$(find tfboost src CMakeLists.txt cmake install -type f ! -name '*.md' -newermt "@$built" -print -quit 2>/dev/null)" || return 0
    if [ -n "$changed" ]; then
        warn "Image '$IMAGE' is older than the C++ sources ($changed). Run again with --rebuild to update it."
    fi
}

build_image_if_needed() {
    local rt="$1"
    if [ "$REBUILD" -eq 1 ] || ! "$rt" image inspect "$IMAGE" >/dev/null 2>&1; then
        log "Building image '$IMAGE' (first run downloads a ROOT base image, be patient)..."
        "$rt" build -f install/Dockerfile -t "$IMAGE" .
    else
        log "Reusing existing image '$IMAGE' (use --rebuild to force a rebuild)."
        warn_if_image_is_old "$rt"
    fi
}

run_container_analysis() {
    local rt="$1"
    local args=(--rm --security-opt label=disable)

    if [ -n "$CONFIG" ]; then
        [ -f "$CONFIG" ] || die "Config file not found: $CONFIG"
        args+=(-v "$(realpath "$CONFIG"):/work/config.cfg:ro" -e TFB_CONFIG=/work/config.cfg)
    fi

    # Input: explicit --input, else ./data/input if populated, else the config's
    # own value (the bundled example points at baked-in example signals).
    local input="$INPUT"
    if [ -z "$input" ] && [ -d "$HERE/data/input" ] && [ -n "$(ls -A "$HERE/data/input" 2>/dev/null)" ]; then
        input="$HERE/data/input"
    fi
    if [ -n "$input" ]; then
        [ -d "$input" ] || die "Input directory not found: $input"
        args+=(-v "$(realpath "$input"):/data/input:ro" -e TFB_INPUT=/data/input)
    fi

    local output="${OUTPUT:-$HERE/data/results}"
    mkdir -p "$output"
    args+=(-v "$(realpath "$output"):/data/results" -e TFB_OUTPUT=/data/results)

    log "Running analysis  (config: ${CONFIG:-bundled example}, input: ${input:-<from config>}, output: $output)"
    exec "$rt" run "${args[@]}" "$IMAGE"
}

# The GUI: the TFBoost image plus one web server (gui/, docs/gui/). It is
# published on this machine only, and it can write to ./data and nowhere else.
run_container_gui() {
    local rt="$1"
    [ -z "$OUTPUT" ] || die "--output doesn't go with --gui: results are in ./data/results."
    [ -z "$CONFIG" ] || die "--configuration doesn't go with --gui: the GUI writes the configuration."

    # Quick when nothing changed: every step is cached.
    log "Building image '$GUI_IMAGE' (the first time takes a few minutes)..."
    local base="$IMAGE"
    [ "$rt" = podman ] && [[ "$base" != */* ]] && base="localhost/$base"
    "$rt" build -f gui/deploy/Containerfile --build-arg "TFBOOST_IMAGE=$base" -t "$GUI_IMAGE" gui

    mkdir -p "$HERE/data/input" "$HERE/data/results"
    local args=(--rm --name tfboost-gui
        --read-only --tmpfs /tmp --cap-drop=ALL
        --security-opt no-new-privileges --security-opt label=disable
        -p "127.0.0.1:$GUI_PORT:8430"
        -v "$HERE/data:/data" -e "TFBOOST_HOST_DATA_DIR=$HERE/data")
    if [ -n "$INPUT" ]; then
        [ -d "$INPUT" ] || die "Input directory not found: $INPUT"
        args+=(-v "$(realpath "$INPUT"):/data/input:ro")
    fi
    # Rootless podman maps the container's root to you. Docker doesn't.
    [ "$rt" = docker ] && args+=(--user "$(id -u):$(id -g)" -e HOME=/tmp)

    log "Open http://127.0.0.1:$GUI_PORT in your browser. Ctrl+C stops the GUI."
    exec "$rt" run "${args[@]}" "$GUI_IMAGE"
}

run_container() {
    local rt="$1"
    log "Container runtime: $rt"
    build_image_if_needed "$rt"
    case "$MODE" in
        gui) run_container_gui "$rt" ;;
        *)   run_container_analysis "$rt" ;;
    esac
}

#------------------------------------------------------------------------------
# Native route
#------------------------------------------------------------------------------
SUDO=""
need_sudo() { [ "$(id -u)" -eq 0 ] || SUDO="sudo"; }

install_deps_native() {
    need_sudo
    if command -v dnf >/dev/null 2>&1; then
        log "Installing dependencies with dnf..."
        $SUDO dnf install -y \
            gcc-c++ cmake git make \
            libconfig-devel tclap tbb-devel fftw-devel \
            root
    elif command -v apt-get >/dev/null 2>&1; then
        log "Installing dependencies with apt..."
        $SUDO apt-get update
        $SUDO apt-get install -y \
            g++ cmake git make \
            libconfig++-dev libtclap-dev libtbb-dev libfftw3-dev
        # ROOT is not in the default apt repositories.
    else
        die "No supported package manager (dnf/apt) found. Install the deps listed in README.md manually, \
or install podman/docker to use the container route."
    fi
}

ensure_root() {
    if command -v root-config >/dev/null 2>&1; then
        log "ROOT found: $(root-config --version)"
        return
    fi
    for c in /opt/root/bin/thisroot.sh /usr/local/bin/thisroot.sh "${ROOTSYS:-}/bin/thisroot.sh"; do
        # shellcheck disable=SC1090
        [ -f "$c" ] && { . "$c"; break; }
    done
    command -v root-config >/dev/null 2>&1 && { log "ROOT found: $(root-config --version)"; return; }
    die "ROOT (root-config) not found. Install ROOT from https://root.cern/install/ \
(and 'source .../bin/thisroot.sh'), then re-run — or use the container route (install podman/docker)."
}

ensure_hydra() {
    if [ -n "${HYDRA_INCLUDE_DIR:-}" ] && [ -f "${HYDRA_INCLUDE_DIR}/hydra/Hydra.h" ]; then
        log "Using HYDRA from HYDRA_INCLUDE_DIR=${HYDRA_INCLUDE_DIR}"
        return
    fi
    HYDRA_INCLUDE_DIR="$HERE/.deps/hydra"
    if [ ! -f "${HYDRA_INCLUDE_DIR}/hydra/Hydra.h" ]; then
        log "Cloning HYDRA headers into .deps/hydra ..."
        mkdir -p "$HERE/.deps"
        git clone --depth 1 https://github.com/MultithreadCorner/Hydra.git "$HYDRA_INCLUDE_DIR"
    fi
    export HYDRA_INCLUDE_DIR
}

build_native() {
    log "Configuring and building the TBB backends (this can take a while)..."
    cmake -S "$HERE" -B "$HERE/build" -DHYDRA_INCLUDE_DIR="$HYDRA_INCLUDE_DIR"
    cmake --build "$HERE/build" -j "$(nproc)" \
        --target analysis_tbb deconvolution_tbb resampling_tbb 3Ddiamond_tbb
}

run_native() {
    if [ "$REBUILD" -eq 1 ] || [ ! -x "$HERE/build/analysis_tbb" ]; then
        install_deps_native
        ensure_root
        ensure_hydra
        build_native
    else
        log "Reusing existing native build/ (use --rebuild to reconfigure)."
        ensure_root
    fi

    # --- analysis: the binary reads ../etc/configuration.cfg from build/ -------
    local cfg="${CONFIG:-$HERE/examples/config.cfg}"
    [ -f "$cfg" ] || die "Config file not found: $cfg"
    cp "$cfg" "$HERE/etc/configuration.cfg"
    local live="$HERE/etc/configuration.cfg"
    if [ -n "$INPUT" ]; then
        [ -d "$INPUT" ] || die "Input directory not found: $INPUT"
        sed -i -E "s#^[[:space:]]*InputDirectory[[:space:]]*=.*#InputDirectory = \"$(realpath "$INPUT")/\";#" "$live"
    fi
    if [ -n "$OUTPUT" ]; then
        mkdir -p "$OUTPUT/plots" "$OUTPUT/data"
        sed -i -E "s#^[[:space:]]*OutputDirectory[[:space:]]*=.*#OutputDirectory = \"$(realpath "$OUTPUT")/\";#" "$live"
    fi
    log "Running analysis natively (config: $cfg)..."
    cd "$HERE/build"
    exec ./analysis_tbb
}

#------------------------------------------------------------------------------
main() {
    local rt=""
    [ "$FORCE_NATIVE" -eq 0 ] && rt="$(detect_runtime)"
    [ "$MODE" = gui ] && [ -z "$rt" ] && die "--gui runs in a container: it needs podman or docker, \
and doesn't go with --native. To run it without one, see docs/gui/DEPLOYMENT.md."

    if [ -n "$rt" ]; then
        run_container "$rt"
    else
        [ "$FORCE_NATIVE" -eq 1 ] && log "Native route forced (--native)." \
                                  || log "No podman/docker found — using the native route."
        run_native
    fi
}

main
