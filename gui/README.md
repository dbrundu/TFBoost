# TFBoost GUI

The graphical interface of TFBoost, in Rust with Leptos. It runs in the browser. From the repository root:

```bash
./start.sh --gui            # then open http://127.0.0.1:8430
```

For development, in this folder:

```bash
cargo leptos watch          # needs cargo-leptos and the C++ programs in ../build
just check                  # format, lint, test
```

The documentation is in [docs/gui](../docs/gui/README.md).

Included fonts: Inter and JetBrains Mono, both under the SIL Open Font License
(texts in [public/fonts](public/fonts)).
