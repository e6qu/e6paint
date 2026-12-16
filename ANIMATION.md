# Animate a board

**New to scripting?** [Open lesson one](https://e6qu.github.io/e6paint/#demo/lesson/1)
or follow the [written course](TUTORIAL.md). Start with a blank canvas.
Create the frame and draw your own objects. Each lesson starts with
an empty editor beside a numbered example. Type the script yourself or
press **Try example**. Follow **Your turn** to change the highlighted line
or add an instruction after it. The guide shows the argument order and
a sample edit using your own objects’ names. Run the changed script to check it.
The [reference](#reference) covers the 20
instructions. For remote practice see [Interactive lessons](API.md#interactive-lessons).

## From practice to your own slide

Run your script in the workshop and choose **Keep on board** to insert
your work. Names already taken on the board get a numeric suffix. The other
lessons stay in the workshop. To start directly on the board instead, follow
these steps.

1. Draw a frame and place a shape inside it. Select the frame, open Camera
   moves, then Code. Use the book icon to revisit a lesson without closing
   your draft.
2. Keep the frame name shown in your draft. Copy a lesson and substitute your
   own frame and object names from Element names. Choose a second frame before
   adapting the linked-scene example.
3. Preview on the canvas. Scrub and check that shapes and camera arrive
   together. Press Escape to return. Save the animation, then enter the
   frame during a presentation to run it.
4. To launch the same scene from a button, select another shape, choose
   Camera moves and target the desired frame. Save the script on that shape.
   Click it during presentation, or use Test button. Saving simple camera
   steps replaces a script on the same owner and vice versa.

A script describes a timeline. Expressions and repeats expand before playback.
Animation updates display copies. Seeking, replaying and leaving the scene
preserve the underlying artwork. Use the [board API](API.md#animation-programs)
for automation such as creating elements or reacting to external data.

## Find and test an action

Open the clapperboard in the top right. Use the template grid in its header
to insert **Stage cues**. Reopen **Scenes** and choose **Scripts**. Each row
shows when its action starts and how long it runs. Play **Spin**, press Escape,
then edit the same row to change the keyframes or code. In **Falcon 9 launch**,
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

## Falcon 9 flight film

Choose **Templates → Scenes → Falcon 9 launch** and press the play icon.
The four linked slides run for 5 minutes 43.6 seconds. Use the cue menu
in the top bar to pause on a planned event or a detail shot. Press Space
to continue. A paused link preserves the exact camera and object poses.

| Slide | Playback | Details to inspect |
| --- | --- | --- |
| Countdown | 109.6 s | Crew access arm, escape and power status, engine chill, nine-engine layout, bell details, ignition, shock diamonds and vertical tower clearance |
| Ascent | 110.2 s | Pitch-over, Max Q, cutoff, stage separation, vacuum engine, grid fins, landing legs and recovery |
| Orbit | 51.8 s | Adapter, capsule and trunk separation, nosecone hinge and docking port |
| Rendezvous | 72 s | Overnight jump, station-relative motion, Harmony, approach hold, soft and hard capture |

The 40 cues include close-ups between mission milestones. Try **Shock diamonds**
at 87.5 seconds in Countdown, then **Vacuum ignition** at 49 seconds in Ascent.
Watch the bright cells in the first shot and the broad, fading fan in the
second. The [ESA plume explainer](https://blogs.esa.int/cleanspace/2016/03/01/what-happens-in-a-rocket-plume/)
describes how changing pressure affects exhaust expansion. Cell spacing,
brightness and the fan profile are stylized to make that contrast legible.
[SpaceX’s Dragon overview](https://www.spacex.com/vehicles/human-spaceflight/)
describes the trunk’s solar panels and capsule escape system.

Try **Engine layout** at 47.8 seconds. The inset shows the wider scene and
outlines the camera view in gold. To add it to another presentation, open
the timeline and use **Actions → Show scene inset** at the start of a close-up.
Move the playhead to the wide shot and choose **Hide scene inset**.
Press H during playback to hide all controls, including this inset.

The amber mission clock interpolates between milestones at a variable rate.
The smaller event stamp stays at the planned time of the last milestone.
The attitude needle follows the illustrated upper stack in the plane of
the screen. The engine diagram switches from the first stage to the upper
stage. The recovery close-up follows the booster separately.

The stamps follow [NASA's May 30 Demo-2 launch plan](https://www.nasa.gov/wp-content/uploads/2020/08/spacex_demo-2_launch_timeline_may30_3.pdf).
The plan lists entry burn twice. The illustration uses the first entry at
T+07:15 and leaves the later interval to the landing sequence.
[NASA's launch photo](https://www.nasa.gov/image-article/launch-of-nasa-spacex-demo-2-mission/)
informed the vertical departure. The [NASA recovery account](https://apod.nasa.gov/apod/ap200613.html)
identifies the drone ship. The vehicle follows the [SpaceX Falcon 9 overview](https://www.spacex.com/vehicles/falcon-9/fairing)
and [Falcon User’s Guide](https://www.spacex.com/assets/media/falcon-users-guide-2025-05-09.pdf)
for stage architecture, engine count and fins. The scene uses original board
geometry. Scale, screen positions, attitudes, camera cuts, intermediate times
and control indicators are illustrative. No individual Demo-2 gimbal traces
were available in these sources. The bells use a neutral orientation in
vehicle coordinates and the exhaust follows their axis. The panel and the
animation do not provide measured flight telemetry.

The last chapter jumps to May 31. It uses the final approach decision in
[NASA’s rendezvous plan](https://www.nasa.gov/news-release/nasa-astronauts-launch-from-america-in-historic-test-flight-of-spacex-crew-dragon/)
and the [station team’s docking report](https://www.nasa.gov/blogs/spacestation/2020/05/31/crew-dragon-docks-to-space-station/).
Soft capture occurred at 10:16 a.m. EDT. Hard capture was complete at 10:27.
The schematic shows all twelve hooks closed together at the end. Individual
hook times and the intervening orbital manoeuvres are omitted.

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

## Direct a group and add cues

Select an object lane and choose **Actions → Move together**. Pick other
objects in the same frame. The first object stays the pivot while the others
rotate and scale around it. A member can belong to one motion lane at a time.
Remove a member in the same menu to animate it separately.

Scrub to a time, open **Actions**, type a name and choose **Set cue**.
Choose **Set text** to update the selected object's label instead.
For commentary that stays readable through a camera move, type a line and
choose **Set caption**. Move to a later time and choose **End caption**.
Press H during playback to hide captions and controls together.
**Show**, **Hide** and **Set color** affect the lane's lead object. The
list beneath the buttons lets you remove individual events at that time.
Click a cue in the menu beside the playhead to return to its exact time.
An author can keep a camera still and use a script containing only events.

## Write a script

Open **Code** and type `@` to find an object. Type a few letters, then
click a suggestion or use the arrow keys and Tab. **Element names** copies
a name to your clipboard. Replace `@stage` below with the name of your frame.

To name an object, right-click it and choose **Rename @…**, or use the
code icon beside it in **Layers**. In the workshop click its name in
**Objects in this scene**. A name is independent of the visible label.
Renaming updates saved references and practice drafts. Comments and
captions keep their original wording.

```text
frame @stage
loop pingpong
camera
at 0 1 0 0 0
let beat 600
repeat 4
  after beat 1+i*0.1 (i+1)*45 sin(i*90)*0.1 0 linear
end
```

The camera turns by 45 degrees per beat, then plays backwards. To animate
an object at the same time, append a track like this with the object's name.

```text
object @sun
at 0 0.6 -30 -0.15 0
at 900 1.1 10 0.05 0 out
at 1200 1 0 0 0 smooth
```

The timeline shows the resulting keys. Code with variables, arithmetic,
comments, relative times or repeats stays intact when you switch tabs.
**Expand to keys** replaces the draft with explicit values so you can edit
them visually. Save only after reviewing the result.

For a reveal, give a case and a label one shared movement. Substitute the
frame and object names from **Element names**. The second object becomes visible
as the group arrives. The timer on a third label counts up to zero.

```text
frame @stage
cue 0 Ready
caption 0 Watch the label as the case turns.
group @case @label
wait 500
after 1500 1.2 30 0.1 0 out
hide @label 0
show @label 2000
text @label 2000 Open
color @case 2000 38BDF8
timer @clock 0 2000 -2 0
cue 2000 Reveal
caption 2000
wait 1000
```

## Reference

Write one instruction per line. Keywords are lowercase. Separate arguments
with spaces or tabs. Blank lines are allowed. A hash starts a comment, even
in a caption. Label words are joined with single spaces. No quotation marks
are required. Use one frame declaration per script. An object reference
starts with `@` and identifies one board element. Names are case-sensitive
and use 1–48 ASCII letters, digits or underscores, starting with a letter.
For example, `object @sun` selects a shape and `after 900 1 0 0 -0.2`
moves it. Numeric IDs from earlier scripts still work. References cannot
be variables or expressions.

A track starts with camera, object or group and lasts until the next track.
Declare each track once. A moving object can belong to just one track.
Each track needs at least one key or wait. An event-only scene gets a still
camera automatically. The key format is
`at milliseconds scale degrees x y [curve] [shear ratio]`.

On a camera track, try `at 1200 1.4 15 0.1 0 out shear 0.35`. The shear
control skews the picture horizontally after rotation. Its value is horizontal
displacement per vertical unit, from −2 to 2. Omit it for zero. Camera framing
shows the inverse crop. Use Play to see the rendered picture. Dive and out
loops require zero shear on the first and last camera poses.

| Instruction | Meaning |
| --- | --- |
| `frame @name` | Use a visible frame as the stage. A slide script targets itself. A button script can target another frame. |
| `camera` | Begin the camera track. Scale 1 fits the stage. |
| `object @name` | Begin a track for a visible object centered inside the stage. Scale 1 preserves its size. Animate the owners of attached lines. |
| `group @pivot @other …` | Move all listed objects around the first object's center on a shared track. |
| `wait ms` | Hold the current pose for a positive interval on the current track. |
| `cue ms name` | Name a seek point. One cue per time. |
| `locator ms on` / `locator ms off` | Show or hide a live view of the full slide and camera footprint. Starts hidden. |
| `caption ms words` | Show a screen-space subtitle until another caption. Omit the words to clear it. |
| `text @name ms words` | Replace a display label. Use a single line. Whitespace separates words and # starts a comment. |
| `show @name ms` or `hide @name ms` | Switch display visibility. Start with a visible board object. |
| `color @name ms RRGGBB` | Set the object's primary color. AARRGGBB adds alpha. Omit the hash. |
| `timer @name start end from to` | Interpolate a signed minutes and seconds label between two playhead times in ms. Values are whole seconds within ±86400. |
| `at ms scale degrees x y [curve] [shear ratio]` | Reach this pose at a whole millisecond from the scene start. Keys on a track must increase in time. |
| `after ms scale degrees x y [curve] [shear ratio]` | Add milliseconds to the last key on this track, or to zero on a new track. Only time is relative. |
| `loop once` | Play once and stop at the end. This is the default. |
| `next @name` | Hand off to a visible frame at the end of a single pass. If it has an entrance script, that script starts automatically. |
| `loop repeat` or `loop pingpong` | Restart or alternate directions indefinitely. |
| `loop dive` or `loop out` | Zoom through repeated projections inward or outward. |
| `let name expression` | Assign a numeric variable. Use one token per expression with parentheses, +, −, *, /, sin or cos. Use ASCII minus in code. Angles are degrees. |
| `repeat count` … `end` | Expand a block 1–256 times. The counter `i` starts at zero. Blocks cannot nest. |
| `# comment` | Ignore the rest of the line. |

### Numbers and expressions

Variables are case-sensitive. Begin a name with an ASCII letter and use
letters, digits or underscores after it. The name `i` belongs to repeat.
Define a number before using it. A later assignment replaces its value.
The last value assigned inside a repeat remains available after the block.
Arithmetic uses multiplication and division before addition and subtraction.
Parentheses override the order. The only functions are `sin` and `cos`.
Keep each expression in a single whitespace-free token, up to 128 ASCII
bytes and at most 16 nested evaluation levels. Use finite numbers. Time and
repeat counts must evaluate to whole numbers. Text is literal, without
variable substitution.

### Time and coordinates

Scale interpolates logarithmically between 0.01 and 64. Camera zoom still
respects the canvas limits. Positive rotation turns clockwise on screen.
Turns can span ±36,000 degrees. X points right and Y points down in fractions
of the stage's width and height, each from −8 to 8. The incoming curve is
`smooth` by default. Choose `linear`, `in`, `out` or `hold` for constant
progress, acceleration, deceleration or a cut at the key. Missing initial
poses start at scale 1 with no offset or rotation. A completed track holds
its final pose until the latest key or event ends. Events use absolute
milliseconds even inside a track. Numeric expressions work in event times.
Events at equal times run in source order. Seeking backwards rebuilds the
display from the saved scene.

On an object track a positive X moves the object right. On the camera it
moves the view center right, so the artwork appears to move left. Offset
units are fractions of the frame even for a tiny object. Angles count full
turns, so 720 animates two rotations. For a timer, both timestamps use
milliseconds and the displayed values use signed seconds. The end timestamp
must follow the start. The clip lasts through the latest key, event or timer
end. A cue names a time without pausing playback.

### Limits and troubleshooting

| What you see | What to check |
| --- | --- |
| Error with a line number | Check the keyword, argument count, spaces inside expressions and unit ranges on that line. |
| Object unavailable | Use a visible object centered inside the chosen frame. For an anchored connector, animate its endpoint shapes. |
| A movement finishes early | Compare times on that track only. A wait on the camera cannot delay a label event. |
| The visual editor protects the keys | Expressions, comments and repeat blocks are preserved. Copy your original source before choosing Expand to keys. |
| A loop cannot link to another frame | Choose Once and give the clip at least 100 milliseconds of duration. |
| A dive is rejected | Start fitted at zero rotation and zero offsets. At the end keep each absolute offset at most `0.5 - 0.5 / final_scale`. At 4× that allows 0.375 on either axis. |
| No automatic motion | Check Reduce motion in the zoom menu. Seeking stays available. |

Programs run as bounded animation instructions. They have no file, DOM or
network access. Limits are 32 KiB of source, 32 tracks, 1,024 moving objects,
512 keys, 512 events, 32 KiB of expanded cue, caption and label lines, 4,096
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
navigate the presentation. Back visits earlier cues, then earlier keys and the prior scene.
With reduced motion enabled, clips open paused and links do not advance
automatically. Cued scenes open at zero so you can step through the story. You can still seek or step through the slides.

To inspect a detail, pan or zoom during playback. Objects freeze at the
current time and you can move the camera freely. Space resumes the authored
path. Scrubbing also restores the scripted framing. Press H for a clear
view, then press H again to bring the controls back.

To share a moment, pause a saved slide and copy the URL. The link includes
the playhead and any camera adjustments you made while inspecting it. A catalog link
rebuilds the original example. Share a room link for customized content.
