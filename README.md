<p align="center">
  <img src="icon.png" width="112" height="112" alt="JinGitGraph Logo" />
</p>

<h1 align="center">JinGitGraph</h1>

<p align="center">
  Ultra-lightweight Git Desktop &amp; SVG Git Graph built in <strong>Rust (Axum)</strong> — inspect commits, diffs, branches, and push manually without opening a heavy IDE.
</p>

## Features

- **Single Binary &lt; 20 MB RAM:** Compiled with Rust + Axum (`include_str!` embedded UI).
- **LingoJin Light &amp; Dark OLED Themes:** Instant theme toggle saved in `localStorage`.
- **Interactive SVG Git Graph:** Colored branch lanes, commit nodes, bezier merge curves, ref badges, and live commit search.
- **Scale-Ready Branch Manager:** Fast search across thousands of branches, `+ Branch` creation, double-click badge to switch, and right-click to copy branch name.
- **Working Changes &amp; Diff Viewer:** Stage/unstage files, inspect line-by-line diffs, commit, fetch, pull, and manual push with confirmation.
- **Built-in Git Terminal:** Resizable drawer with command history, live Fetch/Pull/Push output logging, and automatic Git HTTPS credential storage.
- **Resizable 3-Panel Layout:** Drag borders on Left, Right, and Terminal panels to fit your screen.

## Quick Start

```bash
git clone https://github.com/MyukaQA/jin-git-graph.git
cd jin-git-graph
cargo build --release
./target/release/rust-git-graph
```

Open `http://127.0.0.1:4190` in your browser (or run `./launch.sh` on Linux).

## License

Code is licensed under the [MIT License](LICENSE).
