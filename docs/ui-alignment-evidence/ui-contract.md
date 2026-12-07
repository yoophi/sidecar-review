# Desktop UI alignment

The four Vite apps use Tailwind CSS and the shadcn/ui primitives in the pinned
`@yoophi/ui` workspace. Import the package theme once. Override semantic tokens
locally so independent builds use the same warm canvas, forest primary, legible
muted ink and amber keyboard focus. Use Geist with system and Korean fallbacks.

- Put document identity and primary commands on the top command bar. Use shared
  Button variants for primary, outline and ghost commands, and an accessible name
  for every icon-only command.
- Keep navigation on the left and the inspector or auxiliary content alongside the
  work surface. Keep pane separators keyboard responsive and borders visible.
- Use shared Input for editable fields. Keep native selects, menus and dialog
  behavior when the app already relies on their keyboard interactions.
- Preserve document, diff and graph rendering. Use semantic CSS variables for
  selection, errors and success, and keep shape or text cues for status.
- At 1320×840 and 900×640, inspect overflow, focus and app-specific flows.
