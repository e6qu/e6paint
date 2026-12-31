# Board guide

[Quickstart](docs/quickstart.md) · [Terminology](docs/terminology.md) · [Animation](ANIMATION.md) · [Shortcuts](#shortcuts-and-gestures)

## Find your tools

Choose **Tutorial** to take the board tour or pick Shapes and Drawing, Agile
Boards, Animations or Shaders. In the tour, **Next** highlights the next
control, **Back** revisits it and **Skip** returns to the tutorials.
Animations and Shaders include an [editable practice canvas](TUTORIAL.md).
In **Tutorial → Shaders**, pick an effect to run a starter on a rectangle
or choose **Draw my own**. The gallery shows what each suggested edit does.
On a wide screen, move the pointer over the shape to inspect a pixel's
coordinates and color. The R, G, B and A bars show red, green, blue and opacity.

Read the numbered steps, change the code by hand or choose **Insert edit**,
then select **Run shader**. The preview keeps the last successful run while
you edit. On a phone the Run button stays below the scrolling instructions.
Use **Restore example** to replace the current draft after confirmation.
**All shaders** returns to the gallery. You can revisit each draft during
the session. **Keep on board** copies the current scene and checked script.

Click or tap **?** at the top right for gestures and keyboard shortcuts. The
question mark stays in place when you select an object or draw.
It glows for the first 30 seconds after opening the page or until you open Help.
The glow stays off if you enable **Reduce motion** in the zoom menu or your browser.

Hover over an icon to see its name. Narrow screens move some controls into menus.

| Location | What you can do |
| --- | --- |
| Top left | Open **Tutorial** or **AI**, rename the board, open Diagrams or use the three-dot menu to search, export and change settings. |
| Left | Select, draw, erase, add objects or frames, leave comments and undo. Open More tools for image upload and diagram code. |
| Top center | Browse Templates on wide screens. Select an object to change its style, label, order, grouping or actions. |
| Top right | Open Help, Presentations or Scenes, present, project, start a timer, view comments and participants, share or change theme. **Trash** opens the local-data confirmation. |
| Bottom left | **+ Create & browse** opens the work area for presentations, animations and shaders. |
| Bottom center | Switch canvas tabs, add a view, open Scenes or inspect the current selection. |
| Bottom right | Pan, open the minimap or layers, or fit the board. Click the zoom percentage for grid and motion settings. |

Open **AI setup** from the robot face or the main menu. Copy the hosted
server URL or choose a client for exact setup instructions. Follow the
client’s sign-in link to authorize access to your saved board. The account
menu checks for new saved revisions when opened, on focus and every 15 seconds.
Download a saved board and open it explicitly to replace your canvas.
Signing out cancels pending account checks.
[Connect an agent](docs/releases.md#connect-an-agent)

## Use a touchscreen

The board adapts as you rotate your phone. In portrait, tools run down the left
edge. In landscape, they run across the bottom and Help shows the tutorial beside
the shortcuts. Tap the zoom percentage for zoom and minimap controls if the
screen is too narrow to show them all. The tutorial stacks the practice canvas
above the lesson in portrait and puts them side by side in landscape.

Tap a tool and then tap the canvas to place an object. Drag with one finger
to draw or move a selection. Use two fingers to pan and pinch to zoom, even
with a drawing tool selected.

In [Templates](https://e6qu.github.io/e6paint/?demo=1), use the play icon
to present or tap a preview to edit. Tap a topic or scripted button to follow
its path. The bottom arrows move between slides and the house returns to the
board. On an animated slide, use the top bar to pause, resume or scrub. Pinch
to pause for a closer look. Resume to follow the scripted camera again.

## Create and browse the work area

Choose **+ Create & browse** at the bottom left, **+ Create** on a phone,
or **Main menu → Work area** in landscape. Viewers can browse and play saved
work. Editors can also start from a blank board.

| Choose | What opens | What to try |
| --- | --- | --- |
| **+ Presentation** | A blank slide in Presentations | Rename the deck, add a second slide, then press Play. |
| **+ Animation** | A new frame with a moving circle | Scrub the timeline, move the middle key and choose **Save animation**. |
| **+ Shader** | A new rectangle with a shader | Change the formula, preview at a different time and choose **Save fill**. |

These three choices add the starter immediately. Closing the editor leaves the starter
on the board. Undo removes it. To paint existing artwork, select a shape and
choose **Add shader to selected shape**.

Use **All**, **Presentations**, **Animations**, **Shaders** or **Projects** and search by
name or object reference. Choose a name to locate it, **Open** to arrange a
deck, or **Edit** to change an action or a particular paint layer. A timeline
shader also appears under its owning animation. Hidden objects stay in the
list. Show them in **Frames and layers** to visit them.

### Manage an agile board

Choose **+ Agile board**. Start in **Columns** to name and reorder stages.
A limit of zero allows any number of cards. When a column exceeds its limit
its header turns coral. In **Types**, give each category a name and a color.
Open **Cards** to add work, assign a column, type and owner, and write details.
Use the arrows to reorder entries. Move cards out of a column or type before
removing it.

Choose **Generate** to create a frame. Drag a card across the board so its
center is under a different column. The header counts change immediately.
Select the frame and choose the code icon, or open **Work area → Projects →
Edit**. **Update** arranges cards in their assigned columns again. **Delete
project** removes the generated objects together. Undo restores them.

### Generate and edit diagrams

- **+ Mermaid** opens an example picker and source editor. Try Flowchart,
  Sequence, Class, State or Entity relationship. Choose **Generate** and drag
  a node or drag the middle of a connection. Change a label in the source,
  keep its ID, then **Update**. The node keeps its offset and a bent link
  follows its endpoints. **Reset layout and styles** clears manual layout
  offsets and reapplies generated paint. Enable **Highlight critical paths**
  for an acyclic flowchart and reopen it to set per-node durations. Specialized charts such as pie,
  radar and Sankey retain their source and render as a single image.
- **+ BPMN** starts with an approval process. Paste a definitions document
  or use **Insert** to add elements to the example. Connect two IDs with a
  sequence flow. Generate, reposition the parts, reopen the editor and choose
  **Copy saved BPMN with canvas layout**. Update source changes before copying.
  The editor projects process elements onto board shapes. It does not execute
  processes or reproduce every BPMN marker or lane convention.
- **+ Gantt** and **+ DAG** have a common task editor. Enter durations and
  earliest starts in the same units. Fractional durations work too. A duration
  of zero represents a milestone. Choose dependencies by task name and ID.
  The timing list shows how much each task can slip without delaying
  completion. All zero-slack tasks and their tight
  dependencies are coral. Remove dependency cycles before generating.

### Move around the canvas

**Design** is your first view. Use **+** on the bottom tab strip to open
another view of this board. Each tab remembers its own center, zoom and
selection. Edits and undo history are shared. Pick a frame in **Scenes**
to open a tab for it. Opening it again selects the existing tab. Switching
away from the motion editor suspends its draft. Return to that tab to finish it.

Drag tabs to reorder them. Right-click a title or open **…** on the strip to
pin, move or close tabs, close other tabs, or close tabs to the right.
The menu also lists tabs outside the visible strip. Pinned tabs stay on the
left. Unpin them before closing. A scene with an open motion editor stays
open until you save or cancel the edit. The last close starts a fresh view.
Closing a tab leaves the artwork on the board. View state and drafts last
for this board session.

The status bar shows an object's name or reference, or the number selected,
with the width, height and position of the selection in board units. Hover
to see the full line. On a phone, look below the tabs.

Drag the title of **Scenes**, **Actions log** or **Scene REPL** to move the window.
Drag an edge or corner to resize it. The minus minimizes the window and
the square maximizes it. The overlapping squares restore its earlier size
and position. Restore a minimized window with the clapperboard or terminal
icon. The clapperboard is also at the top right.

### Grow a plant or zoom into the Mandelbrot set

1. Open **Scenes** and choose the leaf. The plant studio starts with a sunflower.
2. Choose one of 24 trees, flowers or foliage plants. **Growth** extends
   stems, unfurls leaves, then opens flowers. **Wind loop** starts with a
   mature specimen. Drag the playhead or pause to inspect a branch.
3. Try `start=X` on one line and `X=F[+XL][-XL]` on the next. Increase
   **Generations** to repeat the branches. Try a different angle or wind strength.
4. Choose **+** to insert the scene. The parts are ordinary vector objects.
   Return to **Scenes** to play it or open the pen to edit animation code.
   The original rules are comments in that code. Change rules in the studio
   to generate another specimen.
5. The infinity icon in the studio opens the Mandelbrot preview. Insert it
   the same way. The shader zooms into Seahorse Valley over 28 seconds,
   blending into the start of the next pass. It repeats indefinitely at a
   finite zoom depth.

These are stylized botanical studies. The branching and timing are artistic
approximations. They do not predict how a particular plant will grow.

### Draw, reshape and light a stroke

- Press **P** to draw. Toggle the curved line icon before drawing, or select
  an existing freehand stroke with at least three points and click the curve
  icon. Click again to restore the original samples.
- Press **B** for a cubic Bézier. Drag from the start toward the first control
  point and release. Drag from the end toward the second control point and
  release to finish. The curve stays selected. Drag a round control point to
  change its tangent, or drag a diamond to move one endpoint. Click the
  curve with Select to bring the handles back later. Drag the stroke
  between handles to move it. Shift-drag a corner to scale proportionally
  when a point covers the resize handle. Escape cancels a point drag.
- Bring a pen or Bézier endpoint within six screen pixels of a visible path
  or shape outline to snap it into place. A ring marks contact. Nearby
  endpoints take priority over the middle of a curve. The round tangent
  handles stay free. A single moving shape can also snap to a curve by
  its side ports or rectangle corners. Hold Ctrl/Cmd to move freely.
  Snapping places the object once. Use a connector port for a lasting link.
- Press **E**, choose a diameter and drag across the artwork. A single click
  cuts a disk. One Undo restores the whole gesture. Cut strokes become filled
  outlines. Use Split to separate disconnected pieces. The brush skips locked
  and hidden objects, text, images, frames, project owners and anchored connectors.
- Select a path or vector shape and click the sparkles. Hover over the icons
  to find **Fire writing**, **Cyan glow**, **Neon pulse**, **Electric arc** and
  **Aurora**. Click one to add a pass. Stack a second effect and lower its
  opacity to let the first show through. Adjust **Reach** for the stack
  and choose **Save effects**. Move a different object over the glow and
  use Bring to front to change the stacking order. Reduced motion freezes
  automatic playback.

### Actions log and workspace code

Open **</>** next to the terminal on the bottom bar. The read-only
**Actions log** follows local edits even when closed. Idle redraws and
automatic adjustments to the viewport leave the log unchanged. Dragging
a window records its position and size. The prompt marks
are visual. Copying a line gives you just the executable code.

1. Draw a rectangle. Move and resize it several times. Watch the coordinates
   change in the same `rect(...)` line. For an older object with no retained
   creation call, the first move adds one position command. Later drags update it.
2. Click the canvas Undo arrow. Copy the resulting `undo()` with the
   icon on its left.
3. Open the terminal, paste and press Enter. This undoes the next edit on
   the same board. Enter `redo()` to restore it. Each REPL keeps its
   own input, history, variables and functions. The log never sends it code.
4. Click the funnel and uncheck `select()` to hide standalone selections,
   including future ones. Check any command to bring it back or click the
   eye to show everything. The counter shows how many actions are visible.
   A selection bundled with another command stays with it for replay.
5. The top copy icon copies visible actions. Restore hidden commands first
   if later commands depend on them. Pause to stop capturing actions or
   use the trash icon to forget them. The log holds the latest
   200 entries within 64 KiB, including edits to text you later deleted.
   Opening another board clears the log. Calls use the current board IDs,
   selection and history. Use a macro for portable recordings that rebind IDs.

The source picker also lists **Board JSON**, saved scene scripts, and
fill and line shaders. A timeline shader stays in its scene script.
Use the pen to open the corresponding editor. Board JSON preserves the
complete editable artwork. On a local board you can review a JSON draft
and explicitly replace the board. Replacement resets undo and open tabs.
If the board changed, copy the draft before discarding it and reopening the
current version. Shared rooms allow source inspection without replacement.

### Scene console

Open the terminal icon beside **Macros**. On a phone, open **+ Create**
and choose the terminal icon. Use the **+** inside the console for a separate session with its own
input, history, variables and functions. All sessions edit the same canvas.
The console stays over the canvas while you work. Drag its title to move it. Enter runs a submission. Shift + Enter
adds a line. The up and down icons recall previous entries. The trash
icon clears the local transcript and variables while keeping the artwork.

1. Choose the code icon to load the example. Press Enter. A purple circle
   appears and the console returns its board ID.
2. Enter `dot.move(120, 0).fill("#f19149")`. The same circle moves right
   and turns orange. Try `print(dot.x)` to read its new position.
3. Draw a shape on the canvas. Enter `let a = selected()`, followed by
   `a.pivot(0, 0).rotate(30)` to turn it about its top left corner.
4. Save reusable programs by pasting them into **Macros** and choosing
   **Save locally**. Include the declarations your program needs. Each
   macro run starts with a fresh scope.

For a small animated scene, paste this whole example into the console.

```js
let stage = frame(80, 120, 640, 360, "Launch")
let marker = rect(150, 260, 80, 60, "#4361ee", "Go")
stage.animate(marker, 320, 0, 180, 1600)
stage.play()
```

The marker travels 320 board units and turns half a revolution over 1.6
seconds. Exit playback to change the scene. The
[scene language reference](API.md#scene-language) lists the available
functions, units and limits.

### Record a macro

Choose **Macros** beside **+ Create & browse**, or open **+ Create** on a
phone. Choose **Record**, draw a rectangle and move it. **Stop** frames
the recorded work as a scene and opens the editable command list. Recording
inside a scene reuses that frame. Unchanged objects stay in place. Change a coordinate or add a line like
`{"op":"move","dx":60,"dy":0}`. **Check code** rehearses on a copy.
**Run macro** applies the commands to the current board. Undo follows the
recorded steps. Use **Save locally** to keep a named copy on this device.
For a moving object, the play icon previews the captured motion, the motion
icon opens its animation code, and the copy icon copies that code. A new
scene includes the movement path. If the scene already has animation code,
the captured clip is offered separately so you can choose what to keep.
Timing uses edit steps. Change key times in the animation editor for pauses
or different speeds.

The [macro reference](API.md#macros) explains references and limits.

## Draw and connect

### Paint and rotate a shape

The shape toolbar has four controls. **Fill color** paints the interior.
**Fill style** selects a pattern or shading. **Line color** paints the
outline. **Line style** controls its width and dash pattern. Choose them
before drawing to set defaults or after selecting to change existing work.

For a custom gradient, select a shape, open **Fill style** or **Line style**
and choose **Gradients & shaders…**. Choose **+ Gradient**, pick a direction
and two endpoint colors, then **Save fill**. Use **Convert to shader** to
edit the equivalent formula. Set a positive line width to see line effects.
An opaque shader can cover the base color. Disable the layer to see the base.

Hover over an icon for its name. Select several objects and open **Color**.
Choose the solid disk for fill or the ring for line color. Split swatches
show mixed colors. New stickers and sticky notes have folded paper, a
shadow, and a separate **Text color** control for the symbol or label.
Choose **Automatic** to restore contrast.

Use the opacity slider for a percentage or edit **α** for an exact value
from 0 (transparent) to 255 (opaque). With mixed colors, moving the opacity
slider preserves the different colors. Fill, line, text, gradient stops
and shader layers have separate controls.

Click the border of an ungrouped shape to select it. Click the border again
at your own pace to switch from square resize handles to round rotation
handles. Drag the crosshair to move the pivot. Drag the dial or a round
handle for continuous rotation, hold Shift for 15° steps, or type an angle in
degrees. **Reset rotation center** recenters the pivot. Click the shape
again, close the dial or press Escape to return to resizing with the same
objects selected. You can also open **Arrange → Show rotation handles**.

Select several shapes and click the outer border. Each shape turns about
its own crosshair. Drag one to reposition just that center. The dial starts
at zero and adds the same angle to each object. **Group** to turn objects
together while keeping their identities, or **Merge** to make a single
path. A group has one temporary pivot until you leave rotation mode.
Ungrouping restores access to the individual saved pivots.

Drag a square handle to stretch the selection. Hold Shift to keep its
proportions. At an angle the editor keeps the shape's local axes square
to one another, so a stretch across several tilted objects can end up
wider or narrower than the pointer rectangle.
Use **Arrange → Flip horizontally** or **Flip vertically** to mirror the
selection across its center.

Select two or more objects and open **Align and distribute** on the
selection toolbar. The first row moves objects horizontally and the second
moves them vertically. The first three icons in each row align the near
edges, centers or far edges to the selection box.

With three or more objects, the fourth icon spaces their centers evenly.
The fifth leaves equal gaps between neighboring edges. Both keep the outer
objects fixed when there is room. If the objects cannot fit without overlap,
equal gaps keeps the first in place and packs the rest against it, extending
right or down. Each group and each merged path counts once. Undo restores
the layout and the selection together.

Group a selection to give it one bounding box. For a table, select objects
and choose **Arrange → Grid**. Set rows, columns and gap, then apply the
preview. Each group uses one cell.

### Emoji and paper stickers

Click the smiling face on the drawing toolbar. Scroll through 131 symbols in
Faces, Reactions, Nature, Food & play and Objects. Hover over one to read
its name, then click to place it at the center of the view. Each emoji is
one recolorable vector shape. Its selection box fits the visible outline.
Use Fill to recolor it, or drag the corners to resize it. The five paper
stickers follow the emoji in the same picker.

### Combine shapes and paint the result

Select two or more separate objects on one board or slide. Look for the
**Merge / Combine shapes** icon, an overlapping square and circle, beside
Work area at the bottom left or in the selection toolbar above the canvas.
The icon turns purple when ready. Ungroup first to work with group members.
Show hidden items, unlock locked items and remove links, actions or counters first.

Choose **Union** to join, **Intersect** to keep the shared area, **Subtract**
to cut every upper object from the back one, or **Exclude (XOR)** to keep
areas covered an odd number of times. The result uses the back object's
paint. Overlapping edges disappear inside a union. Click any disconnected
part to select the entire shape, then move, rotate, group or merge it again.

Ordinary Merge makes a vector outline from the actual stroke width, arrowheads
and letter outlines. Curves become connected straight segments. Use Undo
to recover the individual control points. Uploaded image silhouettes still
come from their alpha channel.

When an operation removes all visible area, the result stays selected as one
empty shape. Its handles keep the combined bounds. You can move it, merge it
again, or use Undo to restore the originals. After deselecting, use Layers or
drag a selection box across its bounds to reselect it.

To separate disconnected regions, select the shape and click **Split
disconnected pieces** (two boxes with outward arrows) in its toolbar. Holes
stay with their surrounding regions. The pieces start selected together,
with one copy of the label. Undo restores the original shape and selection.
Undoing Merge restores the selected inputs.

For independent shader stacks, toggle **Keep editable layers and operand
shaders** before choosing the operation. This mode combines up to 16 simple
objects or subtracts up to eight cutters. Nested shapes share a four-level
limit. Stickers, text, paths and images in layered mode use sampled artwork
that can look pixelated when enlarged. Splitting a layered result flattens
its paint. Keep a copy to preserve independent layers.

Select a shape and open **Fill shaders…** from
**Arrange**. In a compound, choose an operand to edit its geometry, fill
and outline, or choose **Compound fill** to paint over the whole result.
Turn off **Show operand paint** to keep an operand's geometry as a stencil.
Paint, outlines, hit-testing and connector ports follow the Boolean shape.
An attached wire disappears when an operation leaves the shape empty, then
returns when the shape has geometry again.

Use **+ Shader** to add an effect, then reorder or toggle entries in the fill
stack. During a presentation, **Fill shaders** opens the same stack for the
shapes on that slide. **Run code** applies the draft at the current playhead.
Choose **Edit saved fill** to carry the current draft to the board, then
**Save fill** to keep it.

- **Place once.** Click a tool, then the board. You can also drag a tool
  directly onto the canvas. Drag on the canvas to set the size. Hold Shift
  to constrain proportions or direction, or Alt/Option to draw from the center.
- **Place again.** Choose a shape or connector in the horizontal toolbar.
  Use the looping arrows for repeated placement. Escape returns to selection.
  Use the pin to keep a favorite in the left toolbar. Click it again to unpin.
- **Add a sticky.** Press N and click, or double-click empty space. A default
  sticky is 180 × 180 board units at ordinary zoom. Double-click to add text
  later. Text boxes and comments open for typing immediately.
- **Connect objects.** Select a shape. Click a violet dot to add a connected
  shape or drag the dot to another shape. Drag a line endpoint to reconnect it.
  Hold Ctrl/Cmd to suppress snapping. Select the line to change its route,
  stroke, end markers or label position.
- **Edit a selection.** Right-click for arrangement and editing actions.
  Right-click empty space to insert or paste there. Select a locked object
  in **Layers** to unlock it.

## Format text and lines

Select an object and press Enter or F2 to edit its label. You can also use the text button or double-click a note or text box.
This also works for lines. Press Shift + Enter for a new line in a note.
Use Enter before typing a label that starts with a tool shortcut.

Click the font size to choose Sans or Mono, alignment, size and color.
Formatting affects the whole label. New sticky notes use **Auto fit** to
resize text while you type. Choosing a size switches to manual sizing.
Resizing objects scales their text. Select several notes to format them together.

Choose a fill, pattern, stroke width, opacity and line style in the selection
toolbar. New objects remember your choices. If a shape disappears because
both fill and outline are hidden, choose **Line style → Restore outline**.
**Reset drawing defaults** keeps your pins. The trash icon at the top
right clears the local board, undo history, pins and drawing preferences
after confirmation. Export any work you want to keep first.

## Diagrams and templates

Open **Diagrams** for a flowchart, mind map or org chart. To turn text into
editable shapes, open **More tools → Diagram code**, enter this mol example
and choose **Expand** or press Ctrl/Cmd + Enter.

```text
flow "Review" {
  draft[Draft]
  review[Review]
  publish[Publish]
  draft --> review
  review --> publish : Approved
}
```

For editable source and retained layout, use [**+ Mermaid**](#generate-and-edit-diagrams).
The Code panel can also translate a flowchart subset to mol. After expansion, edit the objects on the board.
Reapplying the source regenerates the diagram. Use the
[animation editor](ANIMATION.md#write-a-script) for motion.

Open **Templates** to browse workshop boards, workflows, BPMN diagrams and
presentations. Use Ctrl/Cmd + F to search. Enter inserts the first match
beside your work. Shift + Enter presents it. Preview colors with the Iris,
Coast, Citrus and Midnight swatches. Undo removes a whole insertion.

On Agile boards, drag a sticky until its center crosses into a new column.
The badges count visible cards. To make your own column, draw a rectangle as
the header and choose **Arrange → Add sticky counter**. Editing the badge text
switches it to a manual label.

## Find and reuse work

Click the minimap icon beside **Frames and layers**. Click the map to jump or
drag the violet viewport to pan. Toggle the icon again to close it. Use **Fit**
to bring the entire board into view.

Press Ctrl/Cmd + F to search the board. Enter and Shift + Enter cycle through
visible matches. Escape closes the results. Copy or duplicate a frame to
include its artwork and nested slides. Cut and Delete affect selected objects.

## Build a presentation on the board

Open **Presentations** with the screen icon at the top right. On a phone,
open **Scenes** first. Start with **+**, choose a template, or select frames
and choose **Create from selected frames**. Use the pen beside the presentation
name to rename the entire deck. The pen beside **Slides** renames one slide.

- **Arrange** — Add a slide beside, below or inside the selected slide. Pan to
  another part of the board and use the plus under the map to add a slide there.
  Drag a slide on the map to move it with its nested slides and attached layers.
  The map icon below the preview moves the entire presentation to your view.
- **Sequence** — The numbers on the map show playback order. Use the arrows in
  the slide list to change that order without moving anything. Click a map region
  or a row to focus it. The fit icon shows the whole presentation.
- **Animate** — Use the motion, timeline and code icons beside the active title.
  Under **Layers**, choose an object to edit its click action. The timeline icon
  next to the Layers tab adds the selected object to the slide's entry animation.
- **Rehearse** — Play the whole deck or start at a slide. Click a nested slide
  to enter it, use ↑ to go up a level and Escape to return to the panel.
  On a deck with two or more slides, enable **∞** to zoom through the last slide
  into the first. Open **Playback…** to set the portal position, scale and
  framing, reserve space for captions, or run transitions continuously.

## Interactive presentations

Press the play icon on a presentation tile to insert it and start presenting.
On desktop or mobile, **Edit slide** opens the selected slide and its layers
on the board. Use **Edit code** to open the slide's animation source and choose
**Save animation** when you're done. In a temporary browser demo, either
edit control opens a separate local copy that you can reopen from its URL
on the same device. On the board, **Main menu → Keep editable copy** keeps
work you've already done in a temporary demo. Opening the board's motion,
code or fill editor also starts a local copy. If the browser reports a write
error, use **Main menu → Retry saving demo copy**.

For scripted slides, **Slide code** shows the source running in the
presentation. **Run code** tries a variation at the same playhead.
**Edit saved code** carries the draft to its slide or button on the board.
Use **Scenes** to find every slide, button and animation in the presentation.
If a collaborator changes the saved action or fill while you edit, copy your
draft and reopen the editor to review their changes before saving.

| Template | How to explore |
| --- | --- |
| Shader Lab | Play 20 linked [fragment shaders](ANIMATION.md#fragment-shaders). Open **Shader code** during playback to change a formula and see it run. Choose **Edit code** to save changes. Use **+ Shader** to add an effect at the playhead. |
| Planets: Extended Edition | Follow the [delta-v map](docs/planets.md) through 20 landings and a Venus airship flight. Open **Slide code** to edit the [planetary instruments](ANIMATION.md#planet-views-and-flight-readouts), or use **+ Instrument** to build your own scene. |
| Ocean explorer | Choose Reef or Deep sea. Each habitat has its own Surface button. |
| Stage cues | Click Spin, Bounce or Close-up to rehearse three independent actions. |
| Falcon 9 launch | Follow [Demo-2](ANIMATION.md#falcon-9-flight-film) from Kennedy to the space station. Jump to any of 40 shots, from the engine layout to Dragon’s final approach and docking. |
| Storyboard | Edit three shots and their camera transitions before presenting. |
| Cutscene | Open the sunrise scene to animate the title, sun and camera on independent tracks. |
| Linked animation | Follow a signal across three slides with automatic handoffs. |
| Infinite zoom | Dive through a repeating geometric scene. Select Infinite out in the timeline to reverse it. |
| Project pitch | Click **Next chapter** to follow a two-step camera move. |
| Zoomable topics | Click a topic to enter it. Click **Map** or press ↑ to return to its parent. |
| Ultrazoom | Travel from orbit to a cell. On the last slide, click the miniature or press → to dive into the first slide again. |
| Infinite garden | Watch a continuous loop of six editable floral patterns. Pause to explore. Reduce motion starts it paused. |

Open the **Scenes** clapperboard at the top right to find scenes and actions across
the page. Click a name to locate it, the pen to edit, or Play to
test it. The counts filter scenes, triggers and scripts. Select an active count
again to show everything. The gallery icon opens the four scene templates.

Each insertion has its own presentation path. Use **Presentations** in the top
right to switch between them after exiting a talk. To group your own frames,
select them together and choose **Arrange → Create presentation**. Use
**Release from presentation** to detach selected custom frames.

## Add motion and buttons

**Choreograph a presentation** with the **Camera moves** icon in the selection
toolbar. On narrow screens, use **Arrange → Slide motion…** on a frame or
**Arrange → Presentation button…** on a shape, note or label. The board needs
at least one visible frame.

1. Select a frame to define how the camera enters it during slide navigation.
   Select a button to build a separate route through one or more frames.
2. Click the preview to center the view. Drag a corner to zoom and turn, or
   type the zoom, angle and offsets. Set the duration and easing for each move.
3. Duplicate a move, change its framing and use the arrows to reorder it.
   Play rehearses the sequence on the canvas. Escape brings the draft back.
4. Save once for the whole sequence. Click the button while presenting or
   use **Arrange → Test button**. Delete all moves and save to clear the action.

**Add keyframes** with the timeline icon inside Camera moves. Scrub the
ruler, add an object and reposition it on the stage. Use **Transition** for
a quick slide change, or open **Code** to write motion with variables,
arithmetic, repeat blocks and links to other slides. Select an object track
and open **Actions** to group parts, change text, visibility or color, or name
a cue at the playhead. Add captions to explain close-ups during playback. The [animation
guide](ANIMATION.md) walks through a cutscene, a script and an infinite zoom.
The top playback controls scrub the animation. The bottom controls navigate
the slide path. The board remains editable after you exit.

## Navigate a presentation

Select a frame and choose **Present**. Without a selection, playback
starts at the first visible frame. Use **Frames and layers** to pick another.

| Task | Control |
| --- | --- |
| See the path | Home opens the overview. Click a frame to fly there. End jumps to the last frame. |
| Step through slides | Use Left and Right or Page Up and Page Down. Enter advances. Click the counter to jump by name. |
| Pause or resume | Space toggles an animation and advances an ordinary slide. Pan and zoom to inspect details. |
| Rewind an action | **Back** returns to the start of the current move, then steps through earlier moves. Outside a script it goes to the previous slide. |
| Play automatically | The clock sets speed and looping. Playback starts at five seconds per frame by default. |
| Hide controls | Press H or choose **Hide controls** in the clock menu. Press H again or tap empty space to restore them. |
| Return | Use the house icon to return to the gallery or board. Escape leaves playback. |

Enable **Reduce motion** in the zoom menu for instant transitions.

## Project to a TV or second display

On the website, choose the **cast icon** at the top right. On smaller screens
with sharing enabled, choose **Share → Project to a display**. During a presentation, use the cast icon beside Overview. On very
narrow screens it lives in **Playback settings**.

- **TV or projector** opens the browser’s [device picker](https://developer.chrome.com/blog/present-web-pages-to-secondary-attached-displays/).
  Use HTTPS or localhost. Support depends on the browser and the receiver.
- **Audience window** opens a clean view. Move it to a connected display.
  Press **F**, double-click, or use the full-screen icon. Allow pop-ups for
  the site if prompted. For Chromecast, use [Chrome’s Cast command](https://support.google.com/chrome/answer/3228332)
  in the audience window and choose the tab source.

You can switch tabs while projecting. Playback and captions continue from the
same clock while the browser lets the page run. Freezing or discarding the
tab, or putting the computer to sleep, can still interrupt projection.
Use the original tab to draw, pan, zoom, navigate slides
or scrub an animation. Viewers see the current board view and scripted
captions. Toolbars, selection handles, collaborator cursors and camera insets
stay on your screen. The audience view uses browser fonts and SVG rendering,
so type and sketch effects can differ slightly.

Choose the active cast icon and **Stop projecting** to disconnect.
Projection started during playback ends when you leave the presentation.
Projection started from the board continues when you return to editing.
Closing the audience window or leaving the site ends the session.

## Share a board or a view

In the web app, use **Share → Share edit link** to create a shared board.
The creator gets the **Owner** role and can reopen the owner address in the
same browser. The browser stores ownership with its local site data.
The share menu shows the owner's display name even when they are offline.

| Role | Access |
| --- | --- |
| Viewer | See the board and use live pointers |
| Editor | View and edit the board |
| Admin | Edit and share viewer or editor links |
| Owner | Edit and share viewer, editor or admin links |

Use **Share** to copy a link with the access you want to grant. Anyone who
receives a copy of an invitation can use its role, so treat links as secrets.
Older shared boards retain their existing editor and viewer access.

Open **People on this board** from the top toolbar or the **Share** menu to
see who is connected, set your display name, or jump to someone’s live
pointer. Idle people stay on the roster while connected.

- You see your edits immediately. Other participants receive them after the
  relay saves the batch. Live pointers update separately.
- **Saved on this device · sending to room…** means the browser saved your
  draft and is still waiting for the relay. Keep your browser's site data to
  recover pending edits when you reopen the room.
- For a local test, start the relay at `http://127.0.0.1:8480`. To collaborate
  across devices, use `?relay=https://your-relay.example` with a trusted relay
  reachable by everyone. [Local setup](CONTRIBUTING.md#run-the-app) · [Self-hosting](deploy/README.md)

**Share a specific view** by copying the browser address after selecting a
demo item, opening a slide or zooming into a detail. For example, open
[slide three of Ultrazoom](https://e6qu.github.io/e6paint/?demo=1#demo/ultrazoom/coast/slide/3).
A fresh tab rebuilds that example in a temporary board with playback paused.
Demo links show the built-in content. To share your own slides or edits, use
a collaboration room and copy the view link at the destination. A local
`#board/…` address alone only points into your own saved board.

**Share a guide** by opening [Help](https://e6qu.github.io/e6paint/#help),
[AI setup](https://e6qu.github.io/e6paint/#ai) or
[Tutorials](https://e6qu.github.io/e6paint/#demo/tutorial). Choosing a client,
tour step, guide or lesson updates the browser address. If you're in a shared
room, share only the editor address and the part starting with `#`, such as
[the Share tour step](https://e6qu.github.io/e6paint/#tour/share).
The query string can contain your room invitation.

## Save and export

For an animated scene choose **File → Export → Scene → Animated GIF** or **GIF** in the wide playback bar. [Choose a time range and size](ANIMATION.md#export-an-animated-gif). On desktop, open the share icon for [server sync and MCP activity](MCP.md#desktop-connections).

On a Shauth-enabled site, open the editor directly to draw, autosave on this
device, or download a board file. Choose the **face** at the top right to
sign in with Shauth and share a board or join a room. After signing in, the
face opens your account menu. Save the current board, download your saved
board or sign out there. **My account** opens `/me` in a separate tab with
your Shauth profile, saved revision and download control. Choose **Open
board** to open that `.e6p` file on another device. Each account holds one saved
board. The editor asks before replacing it and rejects a save if another
device changed the account board in the meantime.

The regular editor restores your local board from browser storage or the
desktop cache. On desktop, set `E6PAINT_BOARD_DIR` to choose a folder for
the autosaved `board.e6p`. If the editor cannot read a local board, autosave
pauses to protect the original. Export new work before closing. A confirmed
local reset replaces the board.

Open the **Main menu** beside the board title on desktop or mobile. Choose
**Save board file** for an editable `.e6p` with the board’s objects, images,
presentations, and saved scripts. From a local board, choose **Open board
file**, confirm the replacement, then select an `.e6p` or exported `.json`
board. Opening an
unreadable file keeps the current board intact. To open a file while using
a shared room, start from a local board in another tab.

Choose **Upload image** to place a PNG or JPEG in the center of the view.
Uploads above 2,048 pixels on either side are resized proportionally before
they become part of the board. PNG transparency is preserved.

Use **Main menu → Export** for the whole board as SVG, PNG, PDF, or JSON.
The desktop editor opens a save dialog for the export. Choose a filename and
location. In the browser, the export appears in your downloads.
JSON preserves editable elements, embedded images, groups, scenes,
presentations, and scripts. [Board JSON format](API.md#board-json)
Select a shape, a group, or several objects and choose **Export → Selection**
for SVG, PNG, or PDF. Clicking a grouped object selects its group. To export
one member, ungroup first.

Select a scene frame and choose **Export → Scene** for SVG, PNG, PDF, or
embedded HTML. The export is cropped to the frame. Embedded HTML contains the
scene's static artwork and uploaded images in one compact file that can be
opened offline.

From the **Presentations** panel, choose **Export slide** for the active scene
or **Export presentation** for all visible slides. A presentation PDF contains
one page per slide in deck order. The ZIP contains numbered PNGs in the same
order. These exports capture the authored artwork without animation playback.
PDF preserves the rendered appearance as images. The browser limits each
raster buffer to 256 MiB, or 8192 × 8192 pixels for a square.

## Shortcuts and gestures

Use Ctrl on Windows and Linux or Cmd on macOS for the shortcuts below.

| Task | Shortcut |
| --- | --- |
| Pan | Wheel, two fingers, Space + drag, middle drag or right drag |
| Zoom around the pointer | Pinch or Ctrl/Cmd + wheel |
| Select or pan | V for Select, H for Hand |
| Draw | P Pen, B Bézier, E Brush eraser, S Shapes, O Ellipse, A Arrow, L Line |
| Add content | N Sticky, T Text, F Frame, C Comment |
| Switch by number | Keys 1–9 activate Select, Hand, Pen, Rectangle, Ellipse, Arrow, Text, Sticky and Frame in order |
| Select several | Drag on blank space. Shift-drag adds to the selection. Shift-click toggles an object or group. Ctrl/Cmd + A selects all visible unlocked objects. |
| Move | Arrow keys nudge. Hold Shift for ten-point steps. |
| Copy, cut or paste | Ctrl/Cmd + C, X or V |
| Duplicate | Alt/Option + drag or Ctrl/Cmd + D |
| Group or ungroup | Ctrl/Cmd + G or Ctrl/Cmd + Shift + G |
| Rotate or reorder | R rotates 15°. Use `]` to bring to front and `[` to send to back. |
| Edit a label | Enter or F2. Escape finishes editing. |
| Bold, italic or underline | Ctrl/Cmd + B, I or U |
| Undo or redo | Ctrl/Cmd + Z or Ctrl/Cmd + Shift + Z |
| Search | Ctrl/Cmd + F |
| Expand diagram code | Ctrl/Cmd + Enter |
| Export SVG or PNG | Ctrl/Cmd + E or Ctrl/Cmd + Shift + E |

[Quickstart](docs/quickstart.md) · [Board API](API.md) · [All guides](README.md)
