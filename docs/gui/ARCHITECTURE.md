# Architecture

```
browser ── pages (WASM) ──HTTP──► tfboost-gui ──process──► analysis_tbb, …
                                      │                        │
                                      └──── data/results/<run>/ ◄
```

One server program renders the pages, answers their calls, and starts the C++
programs. There is no database: a run is a folder.

## Crates

All in [`gui/crates`](../../gui/crates).

| Crate | Holds | Knows nothing about |
|---|---|---|
| `domain` | Forms, checks, the `.cfg` writer, circuit formulas, reading signals and histograms, plot geometry. Pure functions, compiled for the server and the browser. | files, processes, Leptos |
| `engine` | Browsing, preparing and following runs, reading results. | HTTP, Leptos |
| `app` | Pages, components, server functions. Compiled twice: feature `ssr` for the server, `hydrate` for the browser. | processes |
| `frontend` | The WASM entry point. | |
| `server` | Command line, routes, request checks. | |

`server` and `frontend` must never be built by one cargo command. Cargo would
merge the features of `app`, and neither build would be right. The recipes in
[`gui/justfile`](../../gui/justfile) keep them apart.

A form is a struct of text fields (`AnalysisForm`, …). `Job::config()` checks
it and returns either the `.cfg` text or a list of problems, each with the name
of its field. The browser calls it on every key to show the file and the
problems; the server calls it again before running and trusts only its own
answer.

## The life of a run

`Engine::start` in
[`engine/src/runs.rs`](../../gui/crates/engine/src/runs.rs):

1. **Check.** The form, then the files it names (`prepare.rs`): they exist, the
   first one has the right columns, there are enough noise files. The C++
   programs crash on most of these.
2. **Create the folder** `data/results/<UTC time>-<program>/`:

   ```
   etc/configuration.cfg   the configuration
   build/                  where the program starts; removed after success
   data/                   output signals
   plots/                  TFBoost's plots and histograms
   log.txt                 the program's output
   run.json                settings, status and times
   ```

3. **Start** the program in `build/`. The programs read `../etc/<name>.cfg`
   relative to where they start, so each run gets a private configuration
   without changes to the C++ code. The program is started directly, not
   through a shell: nothing in a path or a name can be run as a command.
4. **Follow.** Output is read line by line into `log.txt`, the last 200 lines
   kept for the page, and progress, warnings and errors picked out
   (`domain/src/progress.rs`).
5. **Collect.** The other three programs leave results in places of their own;
   these are moved to `data/`.

The page asks for the state once a second while a run lasts. If the server
stops, its running program is killed, and the run is marked *Interrupted* at
the next start.

## Security

The GUI has no login. What protects it:

- It is published on `127.0.0.1` only.
- **Other web sites.** A page open in the same browser could send requests
  here. The server refuses names it doesn't know (`Host`) and changes that
  don't come from its own pages (`Origin`). See
  [`server/src/guard.rs`](../../gui/crates/server/src/guard.rs).
- **Files.** Paths from the browser are resolved, links included, and must lie
  in the data or examples folder.
- **Pages** carry a strict Content Security Policy. No inline styles: position
  things with SVG attributes or classes.
- **The container** has a read-only file system, no capabilities, and can
  write only to `/data`.

To reach the GUI under another name, for example through an SSH tunnel with a
host alias, add it to `TFBOOST_ALLOWED_HOSTS`. Don't publish it on a network:
whoever reaches it can read the data folder and use your CPU.

## Tests

`just check` in `gui/` runs all of them.

- `domain` compares its configuration keys with the ones the C++ sources read.
  Adding a key to `ConfigParser.h` without the GUI makes a test fail.
- `engine/tests/runs.rs` goes through whole runs with shell scripts in place of
  the C++ programs: success, crash, an error with exit status 0, cancel, bad
  input, paths that try to escape.
- `server` tests which requests are refused.
