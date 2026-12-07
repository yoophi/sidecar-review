# Sidecar Review

The original review screen used system typography, white/blue selection colors
and two custom split handles. The file tree filters the active session's diff
and code blocks. The current app has no comment composer or thread storage.

The updated screen uses shared shadcn/ui Button variants and
CollapsibleResizablePanels with persistent expanded widths. CodeMirror diff and
file filtering retain their existing behavior.

- Before and after at 1320×840 and 900×640 use the same synthetic review
  document, injected through the Tauri frontend IPC boundary.
- Chrome loaded the production output with two visible panel separators and
  no page-level horizontal overflow at either size.
- File selection narrowed the review to one block. The all-files button
  restored the review, and the diff mode button switched to split rendering.
- ArrowRight on a separator resized the panel. The stored width was restored
  on reload. Rust tests passed for MCP review flow and file repository reopen.
