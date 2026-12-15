# Animate a board

## Find and test an action

Open the clapperboard in the top right. Use the template grid in its header
to insert **Stage cues**. Reopen **Scenes** and choose **Scripts**. Each row
shows when its action starts and how long it runs. Play **Spin**, press Escape,
then edit the same row to change the keyframes or code. In **Launch sequence**,
the arrow in a script row names the next scene. In **Ocean explorer**, search
for “Surface” to find the return buttons for both dives.

To add a trigger, select a shape or label on a board with a frame. Open
**Scenes** and click **+** in the header to choose its camera moves or script.
On a wide screen you can keep the list open while selecting objects.

The panel lists frames from every presentation and any buttons outside them.
**Triggers** includes both entrance actions and clickable buttons. **Scripts**
shows the subset written as animation programs. If the panel reports an issue,
click the count to isolate the broken actions. Edit a target or unhide the
missing scene in Layers, then check the panel again.

## First keyframe

1. Insert **Cutscene** from **Templates → Animation**. Select the outer frame
   and open **Camera moves** in the horizontal toolbar. On a small screen use
   **Arrange → Slide motion…**. You can also start with any frame and click
   the timeline icon beside the code icon.
2. Select the sun's ellipse track and click halfway along its row. Click a
   destination on the stage. This inserts a key and leaves the original sun
   in place on the board. Drag the corners to resize and rotate. You can type
   all four properties instead.
3. Drag a diamond to retime it or select it and edit **Key at**. Click the
   ruler to scrub. The plus adds the current pose at the playhead. If the
   playhead is on a key, it copies the pose past the end of the animation.
4. Use **+ Object** to add another layer. Each track has its own timing.
   Anchored connectors follow animated shapes during presentation. Select
   the camera track to frame the scene.
5. The play icon beside the time runs the timeline in the editor. The play
   icon in the footer rehearses on the actual canvas. Press Escape to return
   to the draft. **Save animation** commits the complete program in one undo
   step. To clear a saved script, open it and use the trash icon in the footer.

For a simple slide change, start on a frame without a script and choose
**Camera moves → Transition**. Cut, Glide, Push in, Pull back, Pan right and
Spin set the selected move. Simple moves fly from the incoming camera. A
timeline starts at a defined pose. A button can still use the simple editor
to visit several destinations. Each timeline has one stage and can hand off
to the next slide.

## Write a script

Open **Code**. **Element IDs** copies handles from this board. Keep the
frame number from your draft. Replace 12 with that number in the example.

```text
frame 12
loop pingpong
camera
at 0 1 0 0 0
let beat 600
repeat 4
  after beat 1+i*0.1 (i+1)*45 sin(i*90)*0.1 0 linear
end
```

The camera turns by 45 degrees per beat, then plays backwards. To animate
an object at the same time, append a track like this with the object's ID.

```text
object 18
at 0 0.6 -30 -0.15 0
at 900 1.1 10 0.05 0 out
at 1200 1 0 0 0 smooth
```

The timeline shows the resulting keys. Code with variables, arithmetic,
comments, relative times or repeats stays intact when you switch tabs.
**Expand to keys** replaces the draft with explicit values so you can edit
them visually. Save only after reviewing the result.

### Reference

Each instruction occupies one line. The key format is
`at milliseconds scale degrees x y [curve] [shear ratio]`.

On a camera track, try `at 1200 1.4 15 0.1 0 out shear 0.35`. The shear
control skews the picture horizontally after rotation. Its value is horizontal
displacement per vertical unit, from −2 to 2. Omit it for zero. Camera framing
shows the inverse crop. Use Play to see the rendered picture. Dive and out
loops require zero shear on the first and last camera poses.

| Instruction | Meaning |
| --- | --- |
| `frame ID` | Use a visible frame as the stage. A slide script targets itself. A button script can target another frame. |
| `camera` | Begin the camera track. Scale 1 fits the stage. |
| `object ID` | Begin a track for a visible object centered inside the stage. Scale 1 preserves its size. Animate the owners of attached lines. |
| `at` or `after` | Set an absolute time or add milliseconds to the previous key in this track. Times must increase. |
| `loop once` | Stop at the end. Add `next ID` to enter another frame automatically. |
| `loop repeat` or `loop pingpong` | Restart or alternate directions indefinitely. |
| `loop dive` or `loop out` | Zoom through repeated projections inward or outward. |
| `let name expression` | Assign a numeric variable. Use one token per expression with parentheses, +, −, *, /, sin or cos. Use ASCII minus in code. Angles are degrees. |
| `repeat count` … `end` | Expand a block 1–256 times. The counter `i` starts at zero. Blocks cannot nest. |
| `# comment` | Ignore the rest of the line. |

Scale interpolates logarithmically between 0.01 and 64. Camera zoom still
respects the canvas limits. Positive rotation turns clockwise on screen.
Turns can span ±36,000 degrees. X points right and Y points down in fractions
of the stage's width and height, each from −8 to 8. The incoming curve is
`smooth` by default. Choose `linear`, `in`, `out` or `hold` for constant
progress, acceleration, deceleration or a cut at the key. Missing initial
poses start at scale 1 with no offset or rotation. A completed track holds
its final pose until the longest track ends.

Programs run as bounded animation instructions. They have no file, DOM or
network access. Limits are 32 KiB of source, 32 tracks, 512 keys, 4,096
expanded instructions and 600,000 ms per scene. Loops and links need at least
100 ms. For general board automation, run JavaScript in your own client
through the [board API](API.md#animation-programs).

## Infinite zoom and linked scenes

Try **Infinite zoom**. The first pose fits the slide and the last pose frames
a smaller copy. End at 2× or greater with a whole number of turns and keep
the crop inside the slide. The player reuses the same coordinates on each
pass. Use matching first and last object poses to avoid a visible jump.

Try **Linked animation** to see a signal pass through three scenes. In the
timeline choose **Once**, then replace **End here** with a destination.
The top controls pause, resume and scrub the current clip. Bottom controls
navigate the presentation. Back visits earlier keys, then the prior scene.
With reduced motion enabled, clips open paused and links do not advance
automatically. You can still seek or step through the slides.

To inspect a detail, pan or zoom during playback. Objects freeze at the
current time and you can move the camera freely. Space resumes the authored
path. Scrubbing also restores the scripted framing. Press H for a clear
view, then press H again to bring the controls back.

To share a moment, pause a saved slide and copy the URL. The link includes
the playhead and any camera adjustments you made while inspecting it. A catalog link
rebuilds the original example. Share a room link for customized content.
