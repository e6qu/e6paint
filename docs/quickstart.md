# Quickstart

[Open e6paint](https://e6qu.github.io/e6paint/) in a browser with WebGL 2.
You can draw and present without an account or a server of your own.
For a local build, see [Contributing](../CONTRIBUTING.md#run-the-app).

Choose **Tutorial → Take the board tour** to find the drawing tools, templates,
navigation, sharing, Trash and AI setup. The **?** button opens gesture and
keyboard help.

## Try a demo on your phone

Open the [demo gallery](https://e6qu.github.io/e6paint/?demo=1). Swipe up to
browse, then tap the triangle beside a presentation to play it. Tap a thumbnail
to edit a template on a temporary board. Rotate your phone for a wider view.
Use two fingers to move around and pinch to zoom. See the [touch controls](../UX.md#use-a-touchscreen).

## Make a two-step diagram

1. **Find space.** Your first board opens with a sprint retrospective.
   Hold Space and drag until you have a clear area. Hover over any icon for its name.
2. **Add a note.** Press N and click once. The empty sticky is ready to move.
   Double-click it, type *First draft* and press Escape to finish.
3. **Draw a step.** Press S and drag a rectangle beside the note. With the
   rectangle selected, press Enter, type *Review* and press Escape.
4. **Connect the steps.** On the selected rectangle, click a violet dot to add
   a connected shape. Label the new shape *Publish*. Drag it to check that
   the line follows. Double-click the line to add *Approved*.
5. **Adjust the view.** Pinch or use Ctrl/Cmd + wheel to zoom around the pointer.
   If you lose your drawing, use **Fit** at the bottom right or click the minimap.

To undo a change, press Ctrl/Cmd + Z. To stop placing shapes, press Escape.
Click a selected rectangle to rotate it. Click again to return to resizing
and connecting. Open **Fill style** or **Line style** to try a gradient.
[More drawing tools and shortcuts](../UX.md#draw-and-connect)

## Present the result

For a fresh slide, animation or shader, choose **+ Create & browse** at the
bottom left. The [work area](../UX.md#create-and-browse-the-work-area) also
lists the work already on your board.

Press F and drag a frame around the diagram. Select the frame and choose
**Present** at the top right. Press Home for an overview, click the frame to
zoom back in and press Escape to return to editing.

For a second slide, open **Presentations** and create a presentation from
the selected frame. Add a slide beside it or inside it. Use the slide list
to change playback order. [Arrange slides and play a presentation](../UX.md#build-a-presentation-on-the-board)

## Keep or share your work

| Goal | What to do |
| --- | --- |
| Continue on this device | Reopen the same site in the same browser profile. A normal local board autosaves. If saving pauses, export before closing. |
| Keep an editable file | Choose **Save board file** for `.e6p` or **Export → JSON**. Use **Open board file** from a local board to load either format. |
| Add a picture | Choose **Main menu → Upload image** to place a PNG or JPEG. The app resizes large images to fit. |
| Send an image | Use Ctrl/Cmd + Shift + E for PNG or Ctrl/Cmd + E for SVG. |
| Edit with someone | [Set up a relay and share a room link](../UX.md#share-a-board-or-a-view). Copying the address of a local board alone leaves its contents on your device. |
| Show a live view | Open **Share → Project to a display** in the web app and choose a TV or audience window. [Projection controls](../UX.md#project-to-a-tv-or-second-display) |

## Try a separate example

- [Open the temporary gallery](https://e6qu.github.io/e6paint/?demo=1) and
  play **Ultrazoom**. Export edits before leaving. For a permanent copy,
  insert the template on your local board.
- [Animate a rising sun](https://e6qu.github.io/e6paint/#demo/lesson/1).
  Draw the scene, run the example, then change one line. **Keep on board**
  copies the practice scene into the board you opened the tutorial from.
- [Create *First draft* from the CLI](../README.md#cli) and inspect a PNG.
  The example starts a separate board. To let an agent work on it too,
  follow [shared MCP setup](../MCP.md#shared-board).

[Board guide](../UX.md) · [Terminology](terminology.md) · [All guides](../README.md)
