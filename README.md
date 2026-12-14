# sgui

Interactive viewer for specgraph graphs (Rust/WASM UI + small local server). The graph format follows the open specgraph format published by oco-adam/specgraph; sgui is an independent implementation and shares no code with it. Two modes of one app: **Inspector** (force layout, node details sidebar) and **Radial focus** (selected node in the centre, neighbours on rings). Legend, edge bundling, depth filter, fuzzy search, ancestors/descendants bar, optional LLM-written filters.

![sgui viewer showing the layered-webapp example graph](docs/screenshot.png)

The screenshot is generated (`just screenshot`) and checked for freshness in CI (`just check-screenshot`; inputs listed in `docs/screenshot.inputs`).

## Install
- Rust via [rustup](https://rustup.rs), then `rustup target add wasm32-unknown-unknown`
- `brew install trunk wasm-bindgen just` (or `cargo install trunk wasm-bindgen-cli just`)
- Node/`npx` is only needed for the browser e2e tests: `just setup` installs those deps

## Run
```
just serve /path/to/specgraph             # a specgraph dir (has graph.json) or a repo root containing specgraph/
```
Open http://127.0.0.1:8082. Without a path you get a file picker. Try the bundled examples: `just serve example-graphs/03-layered-webapp`.

Keys: `1` / `2` pick Inspector / Radial (also the segmented control in the header), `Ctrl/Cmd+K` opens the search (id, then title, then description; "filter graph to matches" option), `Esc` closes it. All sidebars, panels, the legend and the bottom bar collapse; their state is remembered. Drag the edge of any sidebar or the bottom bar to resize it (arrow keys on the focused edge, double-click resets); "Reset layout" in the header restores all sizes and collapsed states. In the Ask box `Ctrl/Cmd+Enter` runs the prompt.

## Configuration
- User config: `$SGUI_CONFIG_HOME/config.toml` if set, else `$XDG_CONFIG_HOME/sgui/config.toml` if `XDG_CONFIG_HOME` is set, else `~/.config/sgui/config.toml`.
- Project config: `.sgui/config.toml` under the project root (the given dir, or the parent of a graph dir named `specgraph`).
- Precedence per key: built-in defaults < user config < project config (a key unset in the project falls through to the user value).
- Settings panel: "Set as default" writes the user file, "Save for project" the project file. API keys can come from an environment variable (`llm.api_key_env`) instead of the file.

```toml
# ~/.config/sgui/config.toml (user)        # <project>/.sgui/config.toml (project)
[llm]                                       [llm]
provider = "ollama"                         model = "qwen2.5:14b-instruct"
model = "qwen2.5:7b-instruct"
```
Presets: ollama, lmstudio, vllm, openai, openrouter, anthropic; custom ones via `[providers.NAME]` (`kind`, `base_url`, `model`, `api_key_env`).

## Develop
`just lint` (fmt, clippy, tsc) and `just test` (Rust tests incl. the smoke check of all shipped graphs, then Playwright e2e against `sgui serve` on the bundled example graphs). `just build` makes release artefacts. CI (`.github/workflows/ci.yml`) runs lint, the Rust tests, the strict spec check and both e2e suites on every push to main and pull request.

## Validate and generate
- `sgui check [--graph PATH] [--strict]` (or `just check PATH`) validates a specgraph with the ursus JSON Schemas plus integrity checks (links, cycles, hashes, pins); `sgui serve PATH --require-graph` refuses to start on an invalid graph.
- `just gen` regenerates the bundled example graphs deterministically (`crates/sgui-gen`).
