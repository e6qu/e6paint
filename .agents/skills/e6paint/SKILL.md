---
name: e6paint
description: Use the E6Paint MCP server to create, inspect, edit, present, or export boards. Use when the user asks for an E6Paint diagram, whiteboard, slide deck, image, or editable board file.
---

# Work with an E6Paint board

Use the configured `e6paint` MCP server. If it is unavailable, see the
[client setup](https://github.com/e6qu/e6paint/blob/main/docs/releases.md#connect-an-agent).
A private stdio instance starts its own board. To edit the user's existing
board, connect to the host that owns it and confirm its title with `board_read`.

- Inspect the active view and selection with `board_read`. Use `board_search`
  to find named elements, `board_scenes` to inspect frames and links, and
  `board_presentations` to inspect decks. Use the returned `@name` references
  or element IDs in later calls.
- Use `board_work_area` to find presentations, animations and shaders.
  Start one with `board_create_presentation`, `board_create_animation` or
  `board_create_shader`. For a gradient, pass its owner ID, layer index,
  operand path and line flag to `board_convert_to_shader` to edit the source.
- Build with `board_create`, `board_label`, and `board_connect`. Read each
  tool's input schema before composing fields. Use board coordinates for
  geometry and `board_hit_test` with `screen: true` for a point from a screenshot.
- Inspect saved motion with `board_get_script`. Use `board_check_script` or
  `board_preview_script` to validate and preview an animation before committing
  with `board_set_script`. Use `board_screenshot` to check the resulting view.
- Use `board_export` for artwork or slides. Choose the scope and format from
  the tool schema. Use the `snapshot` format for an editable board. On a shared
  host, keep existing work unless the user asks to replace it.

Use the live tool catalog for argument schemas. Read `e6paint://docs/api` for
command details, `e6paint://docs/animation` for motion, or [MCP.md](https://github.com/e6qu/e6paint/blob/main/MCP.md)
for a worked example.
