# Prompt DAG UI alignment evidence

| Viewport | Before | After |
| --- | --- | --- |
| 1320 × 840 | [Screenshot](before-standard.png) | [Screenshot](after-standard.png) |
| 900 × 640 | [Screenshot](before-narrow.png) | [Screenshot](after-narrow.png) |

The baseline was rendered from pre-alignment commit `68cc01c` in a temporary
Vite checkout. All four screenshots use the same built-in template and the
canvas Fit View command.

The editor now uses the shared Button, Input and Resizable panel primitives
with the warm workspace theme. The two inspector tabs share one resizable pane.
The collapsible panel API adds a separate title control, so the editor uses the
package's lower-level separator to keep the existing tab navigation. The narrow
command bar wraps and the inspector remains usable at its 270-pixel minimum.
Condition shape, branch labels, dashed selection and solid execution status
remain distinct.

The browser checks covered condition creation and editing, branch orientation,
execution status, Markdown and XML prompt generation, visible focus and
keyboard adjustment of the panel separator. The Vite build, 25 TypeScript tests,
18 Rust tests and the isolated native MCP smoke test passed. That smoke test
covered conditional edges, multiple windows, concurrent writes and run state.

Rust tests verified YAML and JSON document serialization, validation and reopen
behavior. Automated macOS Save/Open dialog verification did not complete.
