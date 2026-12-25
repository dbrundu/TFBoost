# TFBoost GUI: documentation

The GUI fills in a TFBoost configuration file, runs the program, and shows
the results in your browser. It is written in Rust with
[Leptos](https://leptos.dev), lives in [`gui/`](../../gui), and is shipped as a
container.

| Document | Read it to |
|---|---|
| [REQUIREMENTS.md](REQUIREMENTS.md) | know what the GUI does, and what it leaves out on purpose |
| [ARCHITECTURE.md](ARCHITECTURE.md) | change the code: crates, the life of a run, security |
| [CONFIG.md](CONFIG.md) | know how form fields become `.cfg` keys, and how the C++ programs treat them |
| [DEPLOYMENT.md](DEPLOYMENT.md) | build it, run it, keep it running as a service |

## In one minute

```bash
./start.sh --gui            # then open http://127.0.0.1:8430
```

Put your input signals in `data/input`, or name another folder with
`-i DIR`. The main README has a [first session](../../README.md#your-first-session)
with the example signals.

## State

The GUI covers four programs: analysis, deconvolution, resampling and 3D
diamond. On 25 December 2026 it replaced the earlier one in Python, which is
still in the git history. Building it brought up several bugs in the C++
programs, now fixed: [CONFIG.md](CONFIG.md#fixed-on-25-december-2026) says which
earlier results they affect.
