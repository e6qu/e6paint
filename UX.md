# Board journeys and design review

The primary user is a workshop facilitator who collects ideas, maps decisions
and presents them without leaving the board. The test case is a sprint
retrospective with three frames, twelve notes and a release decision diagram.

## Journey review

| Journey | Friction observed | Design and verification |
| --- | --- | --- |
| Read notes from across the board | The original 126-unit notes used 17-unit text even for a two-word answer. Zooming in to read one note hid neighboring answers. | Auto fit measures words against both dimensions. Short answers grow, explicit line breaks survive and long tokens wrap by grapheme. Test short and long text and resize the note. |
| Write, emphasize and keep typing | The selection strip disappeared on entry. The editor broke lines differently from the final note. | Keep formatting visible, show the measured size and support Ctrl/Cmd+B, I and U. Enter commits a label. Shift+Enter inserts a break. Check that the selected note keeps focus when formatting ends. |
| Make a collection consistent | Only one item exposed formatting. Replacing a complete diagram style would overwrite unrelated settings. | Select like objects and change a single property together. The first object in board order supplies the displayed value. Test two notes with different fonts and one shared change. |
| Turn decisions into diagrams | A two-box example gave no starting point for a branch, a team or a topic map. A perpendicular elbow could run along the target border. | Templates previews show each topology. Each starter creates a named frame, separate editable nodes and bound edges in one undo step. Move a node, follow the arrow, then present the frame. |
| Distinguish relationships | Color alone could not convey categories. Preset widths left large jumps between strokes. | Mix translucent fills, hatch density and four stroke patterns. Preview patterns on the toolbar and verify exported opacity. |
| Present out of order | A question about another topic required a detour through overview. Playback was fixed at five seconds. | Click the counter for named frames, use Page Up or Page Down to resume, and set timing and looping from the clock. Escape restores the working camera. |

The sticky interactions draw on [Miro’s sticky note guide](https://help.miro.com/hc/en-us/articles/360017572054-Sticky-notes).
The interval and loop controls draw on [Prezi’s autoplay guide](https://support.prezi.com/hc/es/articles/360003479154-Reproducci%C3%B3n-autom%C3%A1tica-para-presentaciones-descargadas).
The defaults and keyboard choices are specific to e6paint.

## Layout

An always-open inspector competes with the canvas and pushes the selected
object away from the pointer. The floating strip keeps the camera fixed. Its
main readout shows **Aa Auto** or the chosen size. On small screens emphasis
moves inside that menu and object actions share a single button.

```text
[board title]                                  [Present] [Share]
[tools]      [fill] [Edit text] [Aa Auto] [B I U S] [Arrange …]
             ┌───────────────┐
             │    Release    │ ──────────▶  ◇ Ready?
             │     plan      │
             └───────────────┘                    [map] [zoom]
```

Ink #23253A, violet #5346D7, selection tint #ECEAFF and paper #FFFFFF
keep the interface quiet beside lemon #F7E97B and mint #AEEED6 notes.
Ubuntu Light carries headings and everyday labels. Hack gives technical
labels fixed-width characters. Keep motion in the camera and respect the
existing reduced motion setting.

## Boundaries

Text formatting applies to the whole label. Partial-word rich text would
need a separate document representation for styled spans. Notes saved before
this change keep their fixed sizes until Auto fit is enabled. The diagram
starters are freely editable graphs. They do not automatically rearrange
siblings when a node is added. Presentation timing belongs to the current
session. Presenter-only speaker notes and a second display are still open
journeys.
