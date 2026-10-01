# algo_rythmic_ctrl

Direct a live Strudel performance in plain language. The app opens its own visible
[Strudel](https://strudel.cc/) window, streams code into the editor, and applies
complete revisions automatically. Music keeps playing while the next revision is written.

Built with Rust, Groq streaming completions, and a small Playwright bridge.
Optional [Jev](https://docs.typesafe.ai/introduction) decisions choose a musical
focus before Groq composes the code.

## Start playing

Requires Rust, Node.js 22+, and a Groq API key. Clone the repository if needed:

```bash
git clone https://github.com/SampleBias/algo_rythmic_ctrl.git
cd algo_rythmic_ctrl
```

Install the browser dependencies from the checkout:

```bash
npm install
# Optional when Chromium is already installed on Linux:
npm run browser:install
cp -n .env.example .env
```

Edit `.env` and set `GROQ_API_KEY`. Then:

```bash
cargo run --release -- live
```

The browser opens automatically. Give directions in the terminal:

```text
:gen warm acid house in C minor, 124 BPM, restrained drums and an evolving bass
give the hats more swing and open the filter gradually
strip back to bass and kick for a breakdown
:undo
:stop
:play
:save
:quit
```

No subcommand also starts live mode. Opening files, playback controls, undo/redo,
and saving work without an API key:

```bash
cargo run --release -- live --file examples/warmup.strudel
```

The release binary is `target/release/algo_rythmic_ctrl`. Keep the checkout and
`node_modules` available: it starts `browser/bridge.mjs` with Node.

After the first release build, launch directly from the repository directory:

```bash
./target/release/algo_rythmic_ctrl live
```

## How live revisions work

1. Read the current browser code, including your manual edits.
2. Stream complete lines of the proposed code into the editor as a draft.
   The previously evaluated music keeps playing.
3. Apply only a finished response with exactly one nonempty code block.
4. Check Strudel's active code and immediate error state.
5. On evaluation failure, restore previous music and editor contents and give
   the model up to two repair attempts using Strudel's actual error.

Browser edits or playback changes during generation cancel the proposed revision
so it cannot overwrite them. An interrupted stream restores the editor.
Ctrl+C during generation cancels the request; at the input prompt it stops playback.
`:quit` and end-of-input save the session and close its browser.

Successful revisions support undo and redo. Code snapshots and an event log are
saved under `.algo_rythmic_ctrl/sessions/`. Reopen a saved `.strudel` file with
`:open` or `live --file`. Disk snapshots survive restart; undo/redo is session-local.

## Commands

| Command | Action |
| --- | --- |
| Plain text | Evolve the browser code and play the result |
| `:gen <direction>` | Start a new composition |
| `:update <direction>` | Evolve the current code |
| `:fix` | Repair the browser code |
| `:open <file>` | Load a complete file and play it |
| `:stop`, `:play` | Stop or evaluate the current editor |
| `:undo`, `:redo` | Restore a successful revision |
| `:status`, `:code` | Inspect playback or show code |
| `:save [new file]` | Save code; an explicit filename must not already exist |
| `:share` | Show the last evaluated pattern's URL |
| `:load <file>`, `:set` | Load/list musical references |
| `:history` | Show the saved revision log |
| `:clear` | Clear the AI conversation |
| `:help`, `:quit` | Show help or close the session |

Bare `stop`, `play`, `undo`, and `redo` also work without a model request.

## Configuration

```dotenv
GROQ_API_KEY=your_key
GROQ_MODEL=openai/gpt-oss-120b

# Optional; generation works without Jev.
TYPESAFE_API_KEY=your_typesafe_key
JEV_MODEL=jev-latest

# Optional explicit browser path:
ALGO_BROWSER_EXECUTABLE=/usr/bin/chromium
```

The previous default, `groq/compound`, was
[retired by Groq](https://console.groq.com/docs/deprecations).
Override the new default with `--model` or `GROQ_MODEL`.
An optional `GROQ_API_URL` can point to a compatible chat-completions endpoint,
including a local streaming fixture.

Jev selects rhythm, harmony, texture, arrangement, or general focus. Only recognized,
confident decisions add a hint to the prompt. Errors, timeouts, and uncertain choices
fall back to your full direction. Jev does not write code, hear audio, or authorize
browser actions. `JEV_API_KEY` is accepted as an alias for `TYPESAFE_API_KEY`.

```bash
cargo run --release -- --set ./my_set live
cargo run --release -- live --no-preview
cargo run --release -- live --no-jev
cargo run --release -- live --browser /usr/bin/chromium
```

Set directories load `.js`, `.strudel`, `.txt`, and `.tidal` recursively.
Dependency/build/session directories and symlinks are skipped. References are
limited to 64 KiB per file and 256 KiB combined. Loaded references, current code,
and conversation context are sent to the configured model provider.

## Original terminal commands

```bash
cargo run --release -- chat
cargo run --release -- generate "acid bassline with 808 drums"
cargo run --release -- fix 'note("c3 e3".s("sine")'
cargo run --release -- update --code 's("bd!4")' "add hats"
cargo run --release -- validate 'note("c3 eb3 g3").s("sawtooth").lpf(800)'
```

`validate` runs lightweight local checks without an API key. Live mode uses
Strudel's evaluator as the authority; the legacy validator is not a full parser.

## Troubleshooting

- **401 Invalid API Key:** update `GROQ_API_KEY` in `.env` and restart. An exported
  environment variable takes precedence over `.env`.
- **Node/Playwright missing:** install Node.js 22+ and run `npm install`. Run
  `npm run browser:install`, or select an installed Chromium with `--browser`.
- **Browser closed or evaluation timed out:** restart and reopen a saved session
  file. A timed-out evaluator closes its page to prevent delayed updates.
- **Browser changed while composing:** your edits were kept; repeat the direction
  to use the new code as context.
- **Cannot undo after browser edits:** `:play` commits those edits as a revision.
- **No sound:** check browser/OS audio output. The first Play gesture is automatic.
  The hidden `--headless` option intentionally runs muted for integration checks.

The bridge targets the hosted page's `window.strudelMirror` adapter, an internal
integration point. Startup checks its capabilities, but site updates can require
an adapter change. Evaluation checks activation and immediate errors; late errors
can be inspected with `:status` and corrected with `:fix`. These checks do not
judge musical quality.

## Development

```bash
cargo test
cargo clippy --all-targets -- -D warnings
npm test
npm run test:live
npm run test:e2e
```

Rust tests cover streamed UTF-8, incomplete responses, code extraction, and bounded
Jev decisions. Browser tests cover drafts, rollback, manual edits, undo/redo, stop,
and timeouts with a local fixture.

`test:live` uses real Strudel with muted audio. `test:e2e` runs the actual Rust CLI
and Strudel against a local streaming model fixture, including automatic repair,
truncation, cancellation, and saved revisions. Neither needs an API key; both need
network access to Strudel and a runnable Chromium.

Source map: `src/live.rs` coordinates sessions; `src/groq.rs` handles generation;
`src/jev.rs` supplies focus decisions; `src/browser.rs` handles the local JSON
protocol; `browser/controller.mjs` owns editor transactions and playback.

## License

This controller is MIT licensed; see [LICENSE](LICENSE). Strudel runs from its own
website and retains its own [license](https://strudel.cc/technical-manual/project-start/).
