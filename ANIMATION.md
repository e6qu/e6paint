# Animate a board

[Interactive tutorial](https://e6qu.github.io/e6paint/#demo/lesson/1) · [Written lessons](TUTORIAL.md) · [Terminology](docs/terminology.md)

For your first animation, draw a frame and a shape in the tutorial. Run
the example, then change one line using the syntax under **Your turn**.
If you already have a scene, [add a keyframe](#first-keyframe),
[write a script](#write-a-script) or [look up an instruction](#reference).

[Linked scenes and infinite zoom](#infinite-zoom-and-linked-scenes) · [Example film](#falcon-9-flight-film) · [Practice API](API.md#interactive-lessons)

## From practice to your own slide

Run your script in the tutorial and choose **Keep on board** to insert
your work. Names already taken on the board get a numeric suffix. The other
lessons stay in the tutorial. To animate an existing slide, follow these steps.

1. Draw a frame and place a shape inside it. Select the frame, open Camera
   moves, then Code. Use the graduation cap to revisit a lesson without closing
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

Select an object track and choose **Actions → Move together**. Pick other
objects in the same frame. The first object stays the pivot while the others
rotate and scale around it. A member can belong to one motion track at a time.
Remove a member in the same menu to animate it separately.

Scrub to a time, open **Actions**, type a name and choose **Set cue**.
Choose **Set text** to update the selected object's label instead.
For commentary that stays readable through a camera move, type a line and
choose **Set caption**. Move to a later time and choose **End caption**.
Press H during playback to hide captions and controls together.
**Show**, **Hide** and **Set color** affect the track's first object. The
list beneath the buttons lets you remove individual events at that time.
Click a cue in the menu beside the playhead to return to its exact time.
For a still camera, write a script containing only events.

## Write a script

Open **Code** and type `@` to find an object. Type a few letters, then
click a suggestion or use the arrow keys and Tab. **Element names** copies
a name to your clipboard. Replace `@frame1` below with the name of your frame.

To name an object, right-click it and choose **Rename @…**, or use the
code icon beside it in **Layers**. In the tutorial, click its name in
**Objects in this scene**. A name is independent of the visible label.
Renaming updates saved references and practice drafts. Comments and
captions keep their original wording.

Write the instruction first, then its settings in `key=value` form.
The frame’s `id` identifies your scene. A camera key uses `ms` for time,
`scale` for zoom, `turn` for clockwise degrees and `x` for horizontal
offset. Here `beat` is a variable and `i` counts repetitions from zero.

```text
frame id=@frame1
loop mode=pingpong
camera
at ms=0
let name=beat value=600
repeat count=4
  after ms=beat scale=1+i*0.1 turn=(i+1)*45 x=sin(i*90)*0.1 curve=linear
end
```

The camera turns by 45 degrees per beat, then plays backwards. To animate
an object at the same time, append a track like this with the object's name.

```text
object id=@sun
at ms=0 scale=0.6 turn=-30 x=-0.15
at ms=900 scale=1.1 turn=10 x=0.05 curve=out
at ms=1200 curve=smooth
```

The timeline shows the resulting keys. Code with variables, arithmetic,
comments, relative times or repeats stays intact when you switch tabs.
**Expand to keys** replaces the draft with explicit values so you can edit
them visually. Save only after reviewing the result.

For a reveal, give a case and a label one shared movement. Substitute the
frame and object names from **Element names**. The second object becomes visible
as the group arrives. The timer on a third label counts up to zero.

```text
frame id=@frame1
cue ms=0 words=Ready
caption ms=0 words=Watch the label as the case turns.
group ids=@case,@label1
wait ms=500
after ms=1500 scale=1.2 turn=30 x=0.1 curve=out
hide id=@label1 ms=0
show id=@label1 ms=2000
text id=@label1 ms=2000 words=Open
color id=@case ms=2000 hex=38BDF8
timer id=@clock start=0 end=2000 from=-2 to=0
cue ms=2000 words=Reveal
caption ms=2000
wait ms=1000
```

## Reference

Write one instruction per line. Keywords are lowercase. Separate arguments
with spaces or tabs. Blank lines are allowed. A hash starts a comment, even
in a caption. Label words are joined with single spaces. No quotation marks
are required. Use one frame declaration per script. An object reference
starts with `@` and identifies one board element. Names are case-sensitive
and use 1–48 ASCII letters, digits or underscores, starting with a letter.
For example, `object id=@sun` selects a shape and `after ms=900 y=-0.2`
moves it. Numeric IDs from earlier scripts still work. References cannot
be variables or expressions.

A track starts with camera, object or group and lasts until the next track.
Declare each track once. A moving object can belong to just one track.
Each track needs at least one key or wait. An event-only scene gets a still
camera automatically. The key format is
`at ms=time [scale=factor] [turn=degrees] [x=widths] [y=heights] [curve=style] [shear=ratio]`.
Omit the brackets when typing. Each key starts with defaults of
`scale=1 turn=0 x=0 y=0 curve=smooth` and no shear. A wait holds the last pose.

Use `key=value` without spaces around the equals sign. Set each key once
and use any order except that `words=` takes the rest of the line.
Positional scripts such as `after 900 1 0 0 -0.2` remain valid. Choose one
form per line. Expanding to timeline keys can produce positional syntax.

On a camera track, try `at ms=1200 scale=1.4 turn=15 x=0.1 curve=out shear=0.35`. The shear
control skews the picture horizontally after rotation. Its value is horizontal
displacement per vertical unit, from −2 to 2. Omit it for zero. Camera framing
shows the inverse crop. Use Play to see the rendered picture. Dive and out
loops require zero shear on the first and last camera poses.

| Instruction | Meaning |
| --- | --- |
| `frame id=@name` | Use a visible frame as the stage. A slide script targets itself. A button script can target another frame. |
| `camera` | Begin the camera track. Scale 1 fits the stage. |
| `object id=@name` | Begin a track for a visible object centered inside the stage. Scale 1 preserves its size. Animate the owners of attached lines. |
| `group ids=@pivot,@other` | Move all listed objects around the first object's center on a shared track. |
| `position id=@name ms=time x=widths y=heights` | Insert or adjust an object key after repeats expand. Uses absolute time and frame-relative offsets. Keeps the sampled scale and turn. Group members share the pivot offset. |
| `wait ms=duration` | Hold the current pose for a positive interval on the current track. |
| `cue ms=time words=title` | Name a seek point. One cue per time. |
| `locator ms=time state=on` / `locator ms=time state=off` | Show or hide a live view of the full slide and camera footprint. Starts hidden. |
| `caption ms=time [words=message]` | Show a screen-space subtitle until another caption. Omit the words to clear it. |
| `text id=@name ms=time words=label` | Replace a display label. Use a single line. Whitespace separates words and # starts a comment. |
| `show id=@name ms=time` or `hide id=@name ms=time` | Switch display visibility. Start with a visible board object. |
| `color id=@name ms=time hex=RRGGBB` | Set the object's primary color. AARRGGBB adds alpha. Omit the hash. |
| `shader id=@name start=ms end=ms` … `end` | Paint a rectangle or ellipse with a [fragment shader](#fragment-shaders). |
| `timer id=@name start=ms end=ms from=seconds to=seconds` | Interpolate a signed minutes and seconds label between two playhead times in ms. Values are whole seconds within ±86400. |
| `at ms=time [scale=factor] [turn=degrees] [x=widths] [y=heights] [curve=style] [shear=ratio]` | Reach this pose at a whole millisecond from the scene start. Keys on a track must increase in time. |
| `after ms=time [scale=factor] [turn=degrees] [x=widths] [y=heights] [curve=style] [shear=ratio]` | Add milliseconds to the last key on this track, or to zero on a new track. Only time is relative. |
| `loop mode=once` | Play once and stop at the end. This is the default. |
| `next id=@name` | Hand off to a visible frame at the end of a single pass. If it has an entrance script, that script starts automatically. |
| `loop mode=repeat` or `loop mode=pingpong` | Restart or alternate directions indefinitely. |
| `loop mode=dive` or `loop mode=out` | Zoom through repeated projections inward or outward. |
| `let name=variable value=expression` | Assign a numeric variable. Use one token per expression with parentheses, +, −, *, /, sin or cos. Use ASCII minus in code. Angles are degrees. |
| `repeat count=number` … `end` | Expand a block 1–256 times. The counter `i` starts at zero. Blocks cannot nest. |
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

## Planet views and flight readouts

Planets uses the same slide scripts you can write on a blank board. Draw a
frame, an unlabelled rectangle or ellipse for the view, and a label for a
readout. Open the frame's **Animation → Code** and use **+ Instrument** to
bind either one. During playback, **Slide code** shows the instructions and
**Run code** recompiles your edits at the paused time.

```text
frame id=@scene
let payload 1500
survey id=@planet world=Mars view=orbit start=0 end=8000 from=14500 to=18000 payload=payload dry=0.1 power=100 exhaust=4.4
flight id=@mass world=Mars field=mass start=0 end=8000 from=52000 to=62000 payload=payload dry=0.1 power=100 exhaust=4.4
```

`start` and `end` place the instrument in the slide. `from` and `to` choose
its model time in milliseconds. Use equal values to hold or reverse them to
run backward. You can arrange separate `orbit`, `transfer`, `radar`, `surface`,
`sunset`, `ascent` or Venus `airship` views, or use `journey` to follow the
model's full sequence. `cover` shows a world with the transfer tug. The flight
fields are `clock`, `trip`, `mass` and `operations`. Change `payload` in kg,
`dry` as a fraction, `power` in kW and `exhaust` in km/s. Share a `let` variable
between the view and its readouts to change them together.

## Fragment shaders

[Play Shader Lab](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/1)
or insert **Shader Lab** from **Templates** to keep an editable copy. **Silk**
bends waves into folds. **Eclipse** measures distance from a ring to light
its edge. **Isobaths** slices a moving field into depth contours. Each slide
runs for ten seconds. The full sequence lasts 3 minutes 20 seconds.
Open **Shader code** during playback to see the source at the current playhead.
Change a formula between `shader` and `end`, choose **Run code**, then scrub the
preview or choose **Done** to continue on the slide. Playback edits last for
the session.

Choose **Edit code** during playback to open the slide's saved source.
From the rehearsal editor, choose **Edit saved code** to bring your draft
along. Choose **Save animation** to keep the current formula. Web demos open
an editable copy that saves on the current device. To add a new effect, scrub
to a new start time, open **+ Shader**, choose the surface and select a
thumbnail. The same tools work on a frame and shape you draw on a blank board.

| Scene | What to change in Code |
| --- | --- |
| [Fire](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/4) | Change `time * 1.45` to `time * 0.6` to slow the turbulent flames and sparks. |
| [Ink](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/5) | Two jets inject dye into a simulated fluid. Swap `dyeA` and `dyeB` to exchange their colors. |
| [Fog](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/6) | Raise the mist by changing `y - 0.41` to `y - 0.58` in the bank formula. |
| [Terrain](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/7) | Change the final `0.12` in the height formula to `0.23` to flood the lowlands. The slope comes from two nearby height samples. |
| [Aurora](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/8) | Change `u * 18.0` to `u * 6.0` to broaden the light columns. |
| [Dissolve](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/9) | Replace `uv.x` with `uv.y` to uncover the striped sun vertically. On your own slide, put the artwork you want to reveal behind the surface. |

Fire, Fog, Terrain and Aurora use procedural patterns. Ink computes velocity
and transports two dyes on a grid. Terrain is a shaded overhead height map.

### Light, motion and patterns

| Scene | What to change in Code |
| --- | --- |
| [Caustics](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/10) | Lower both `13.0` factors to `7.0` to widen the pools of light. |
| [Chrome](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/11) | Change `8.0 * rx` to `16.0 * rx` to double the reflected strips of light. |
| [Metaballs](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/12) | Increase the first field’s numerator from `0.14` to `0.22` so it reaches its neighbors sooner. |
| [Kaleido](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/13) | Replace `pi / 5.0` with `pi / 3.0` to fold the motif into six wedges. |
| [Warp](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/14) | Reduce `216.0` to `108.0` to halve the number of star lanes. |
| [Radar](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/15) | Set `time * 1.8` to `time * 0.9` to halve the sweep speed. |
| [Circuit](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/16) | Change both `7.0` factors to `4.0` to draw a larger Truchet tile pattern. |
| [Halftone](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/17) | Lower `ink * 0.62` to `ink * 0.38` to leave more paper between dots. |
| [Rain](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/18) | Change `x + 0.16 * y` to `x - 0.16 * y` to reverse the wind over the skyline. |
| [Arcs](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/19) | Increase `0.34 * fine` to `0.7 * fine` for a more jagged discharge. |
| [Tunnel](https://e6qu.github.io/e6paint/?demo=1#demo/shader-lab/iris/slide/20) | Change `z * 1.5 + t * 2.0` to `z * 1.5 - t * 2.0` to reverse the rings. |

### Paint your first wave

1. Draw an unlabelled shape inside a slide. Select it and choose **Arrange →
   Add shader to slide…**. The shader is clipped to the shape's current form.
2. Choose **+ Shader** and select **Silk** under the shape’s name. This inserts a
   ten-second effect at the playhead. Keep the `shader` line and its `end`.
   Replace the lines between them with the three lines below.

```text
float phase = 2.0 * pi * progress;
float wave = 0.5 + 0.5 * sin(12.0 * p.x - phase);
return vec3(wave, uv.y, 1.0 - wave);
```

3. Drag the preview slider. Red and blue bands move right. Green increases
   toward the top. Change `12.0` to `24.0` for twice as many bands, or change
   `- phase` to `+ phase` to reverse them.
4. Save the animation and present the slide. The shape stays editable with
   its original fill on the board. During playback the effect follows object
   motion and the camera. Use `loop mode=repeat` for continuous motion.

Here is a complete example for a frame called `@frame1` and a shape called
`@panel`. A pulse reveals the shape’s color while the panel turns.

```text
frame id=@frame1
loop mode=pingpong
shader id=@panel start=0 end=4000
float d = length(p.x, p.y);
float ring = 1.0 - smoothstep(0.0, 0.2, abs(d - progress));
return vec4(base.r, base.g, base.b, 0.2 + 0.8 * ring);
end
object id=@panel
at ms=0
at ms=4000 turn=15 scale=0.85
```

### Shape fill stacks

On a selected shape, open **Fill style** or **Line style** and choose
**Gradients & shaders…**. Switch between the **Fill** and **Line** stacks.
Line shaders use the stroke as their initial input and follow the outline
width and dash pattern. Choose **+ Gradient** for two editable colors.
**Convert to shader** reveals the equivalent program for editing. Choose
**Save fill** to keep both stacks on the shape.

Each part of a Boolean compound can have its own stack. In the **Shapes** tree,
choose an operand to paint it, or select **Compound fill** to paint the result.

Layers run from top to bottom in the list. **Over** composites the layer over
the previous color. **Replace** substitutes the layer's output at its selected
opacity. **Mask** multiplies the previous alpha by the layer's alpha. A shader
can read `input.r`, `input.g`, `input.b`, and `input.a` to use the previous result.
On a compound, the initial input is the combined operand paint. Each result is
clipped to the corresponding shape. An existing timeline shader can supply the
initial paint for that shape during playback.

Use **Start** and **End** to set the layer's active interval. Each layer samples
every 40 ms from its own Start and holds the exact End sample. The board
samples the stack at zero.
During a presentation, the stack follows the slide clock, which runs through
the longest active fill layer or authored track. Shorter camera and object
tracks hold their final pose. Slides with fill shaders and camera steps keep
those camera poses. Open **Fill shaders** to test source at the paused time.
The preview includes earlier timeline shader paint. Compound operands
evaluate their own source in local coordinates on the pixels that survive
the Boolean operation.
Running slide code checks it against the current fill drafts. The code preview
shows the live view at the playhead, including camera rotation and shear.
If the sampled scene fails to render, the current source, playhead and camera
stay in use. The locator shows its own rendering errors inside the inset.

### Shader language

The shader body uses a small GLSL-style expression language. Declare each
local once with `float name = expression;`. End with `return vec3(r,g,b);`
for opaque RGB or `return vec4(r,g,b,a);` for straight alpha. Components
clamp to 0–1. Use decimal numbers, parentheses and `+ - * /`. A hash starts
a comment. Each shader has its own variables. Timeline variables can set
`start` and `end` but do not enter the body.

| Input | Meaning |
| --- | --- |
| `uv.x`, `uv.y` | Pixel centers from 0 to 1, measured from the bottom left. |
| `p.x`, `p.y` | Centered coordinates in half-heights. Y runs from −1 to 1. X accounts for the surface aspect ratio so circles stay round. |
| `time`, `progress` | Seconds since this block started and the fraction elapsed from 0 to 1. The header uses absolute milliseconds. |
| `base.r`, `base.g`, `base.b`, `base.a` | Shape color after any `color` events at this time. |
| `pi` | Half a turn in radians. Shader trigonometry uses radians. Timeline angles use degrees. |

- One argument — `sin`, `cos`, `abs`, `sqrt`, `floor`, `fract`, `exp`, `log`.
- Two arguments — `min`, `max`, `pow`, `atan(y,x)`, `length(x,y)`,
  `step(edge,value)` and `mod(value,divisor)`.
- Three arguments — `clamp(value,low,high)`, `mix(a,b,fraction)` and
  `smoothstep(low,high,value)`.

### Noise and fluid fields

`noise(x,y)` returns smooth value noise from 0 to 1. `fbm(x,y)` combines four
rotated noise layers of increasing frequency and decreasing amplitude.
Multiply coordinates to shrink details or add time to move the pattern.
For example, `fbm(uv.x * 4.0, uv.y * 6.0 - time)` drifts upward.

`dyeA(u,v)` and `dyeB(u,v)` return the two dye concentrations from 0 to 1.
`flowX(u,v)` and `flowY(u,v)` return signed velocity components in grid
cells per simulation step. All four functions sample the same 80 × 80 tank
with bilinear interpolation. Coordinates outside 0–1 clamp to its edges.

To see the flow itself, replace the body of **Ink** with the following lines.
Fast currents brighten, and the color shows which dye they carry.

```text
float x = uv.x;
float y = uv.y;
float speed = length(flowX(x,y), flowY(x,y));
float shine = smoothstep(0.0, 1.8, speed);
return vec3(dyeB(x,y), shine, dyeA(x,y));
```

The two jets follow fixed paths. You control the sampling, colors and
duration. The solver advances 250 steps over the block. Increase the
duration to slow it down. Scrubbing back restores the same flow at the same
progress. A shader can use up to 16 distinct field samples per pixel.
Each `fbm` costs four samples. The other field functions cost one each.

### Timing and limits

Before the first block the shape has its board appearance. Each new block
replaces the preceding one on that shape and holds its final sample after
`end`. A `hide` event hides the entire surface. Use a separate object for
`text` or `timer` events. Invalid arithmetic such as division by zero reports
the surface and time. Use a positive denominator such as `max(d,0.001)`
when measuring from a center.

The portable CPU interpreter supports two surfaces and eight blocks per
clip. Each body allows 4,096 ASCII bytes, 96 compiled operations and 20
levels of expression nesting. Samples are 40 ms apart, with the exact end
sample retained. The longest edge is 384 pixels in playback and 192 in
previews. Full GLSL programs, loops inside shaders, textures and vertex
shaders are unsupported.

## Infinite zoom and linked scenes

[Play Mandelbrot zoom](https://e6qu.github.io/e6paint/#demo/mandelbrot/iris/slide/1)
or search Templates for **Mandelbrot**. Open Shader code to change the iteration
limit, camera, escape calculation or palette. The 28-second dive repeats
with an overlapping transition near the end. Edit `depth` to change the
number of zoom doublings.

Use the code icon in Presentations, Work area, playback or the scene editor
to see the whole presentation. The listing groups object definitions, camera
moves, scripts and shaders by slide. Choose a slide to isolate it or copy
all slides. Return to the script editor to run or save changes.

Try **Infinite zoom**. The first pose fits the slide and the last pose frames
a smaller copy. End at 2× or greater with a whole number of turns and keep
the crop inside the slide. The player reuses the same coordinates on each
pass. Use matching first and last object poses to avoid a visible jump.

Try **Linked animation** to see a signal pass through three scenes. In the
timeline choose **Once**, then replace **End here** with a destination.
The top controls pause, resume and scrub the current clip. Bottom controls
navigate the presentation. Back visits earlier cues, then earlier keys and the prior scene.
With reduced motion enabled, clips open paused and links do not advance
automatically. Cued scenes open at zero so you can step through the story. Use the timeline to seek or step through slides.

To inspect a detail, pan or zoom during playback. Objects freeze at the
current time and you can move the camera freely. Space resumes the authored
path. Scrubbing also restores the scripted framing. Press H for a clear
view, then press H again to bring the controls back.

To share a moment, pause a saved slide and copy the URL. The link includes
the playhead and any camera adjustments you made while inspecting it. A catalog link
rebuilds the original example. Share a room link for customized content.

## Planets: Extended Edition

[Open the tour and its mission notes](docs/planets.md). The 24 linked frames
use cues, captions, text changes and camera keys. Open a slide in Code to
edit the script. The shaded disc on a chapter becomes a simulated view
during playback. Its physics and terrain come from the built-in template.
Seeking moves the simulation and the text together. The final slide lets
you zoom through Earth for another lap.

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

## Code navigator and function shaders

Open **Scenes** and use the code icon beside search, or choose the map
icon in a source listing. Search names, object references and code across
presentations. Filter to scenes, triggers or shaders. Locate the owner or
affected shape on the canvas, play a scene or copy the selected source.
Click an identifier to jump to its declaration. In the editable script use
F12 or Ctrl/Cmd-click. Hover over built-ins to see where they are implemented.
Their links open GitHub.

Try this in a shader layer. Change the override value to adjust the speed.

```wgsl
override speed: f32 = 3.0;

fn shade(p: vec2f, time: f32) -> vec4f {
    let q = rotate2d(p, time * speed);
    let wave = pulse(q.x + time);
    return vec4f(cosinePalette(wave, vec3f(0.0, 0.3, 0.6)), 1.0);
}
```

- Define `shade` returning `vec4f`. Declare the inputs you use by name.
  `p` and `uv` are vec2f. `time` in seconds and `progress` in the range
  0–1 are f32. `base` and `inputColor` are vec4f.
- Use f32, i32, bool, vectors, swizzles, arithmetic, comparisons, functions,
  local let and var declarations, numeric overrides, if/else, for, while,
  break, continue and return. The shader subset excludes recursion, resource
  bindings and arbitrary memory access.
- Math includes dot, length, sin, cos, log2, exp2, mix, clamp and smoothstep.
  [The shared WGSL library](crates/editor/src/animation/shader/library.wgsl)
  defines rotate2d, pulse and cosinePalette.
- Keep each fragment within 4096 ASCII bytes, 16 nested calls and 2048
  expanded instructions. CPU playback and exports stop with an error after
  16384 instructions per pixel. The editor samples function-shader clips at
  a 144-pixel long edge during playback and 384 pixels on pause. The standalone WebGPU preview shares a
  512-iteration guard across loops. It uses a white input, a 28-second
  preview clock and a 3:2 canvas. Choose the motion icon on a shader
  entry in a WebGPU browser or copy its generated WGSL with the code icon.

## Export an animated GIF

1. Open a scripted scene. Choose **GIF** during playback or **File → Export → Scene → Animated GIF**.
2. Enter a start time or choose **Start at playhead** during playback. Set duration and frame interval in milliseconds. An interval of 100 ms gives 10 frames per second.
3. Set pixel width. Height follows the scene aspect ratio. Clear **Loop continuously** for one pass.
4. Choose **Export GIF**. The exporter samples forward in scene time on a separate board copy. Editor controls, audio and screen overlays are omitted.

- Duration and interval use 10 ms steps from 20 ms to 60 seconds. The selected range must fit the scene. The last frame holds for the remaining time.
- Both dimensions must fit 2048 pixels. The limits are 600 frames, 120 million sampled pixels and 48 MiB of source SVG. Reduce duration or increase interval for complex scenes.
- Frames use up to 256 colors over white. LZW compression, merging identical frames and storing changed rectangles reduce size. Smaller widths and longer intervals usually produce smaller files.
