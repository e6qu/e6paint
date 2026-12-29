# Animation and shader workshops

[All tutorials](https://e6qu.github.io/e6paint/#demo/tutorial) · [Shapes and Drawing](https://e6qu.github.io/e6paint/#demo/tutorial/shapes) · [Agile Boards](https://e6qu.github.io/e6paint/#demo/tutorial/agile) · [Animations](https://e6qu.github.io/e6paint/#demo/tutorial/animations) · [Shader gallery](https://e6qu.github.io/e6paint/#demo/tutorial/shaders) · [Animation reference](ANIMATION.md#reference)

Bookmark any lesson or [board tour](https://e6qu.github.io/e6paint/#tour/drawing)
step from the address bar. Back and Forward revisit the pages you opened.
For example, [Move a wave](https://e6qu.github.io/e6paint/#demo/lesson/23)
opens the shader on practice artwork. A new visitor gets the example.
Your edits stay in your session.

Choose **Tutorial**, then **Animations** or **Shaders**.
For shaders, choose a picture to run a lesson on a practice rectangle, or
choose **Draw my own**. Read the three steps beside the preview. Type the
suggested change or choose **Insert edit**, then **Run shader** to check it.
Choose **All shaders** to return to the six examples.

For animations, follow the steps below.
Start with a blank practice canvas. Build a scene,
run an example and change one instruction at a time. Use the lesson menu to
return to a draft or skip ahead. Sharing a lesson link shares its number only.

## Before you write a script

1. **Make a frame.** Choose a background and create a frame. Its edges define the shot.
2. **Draw an object.** Pick a circle, rectangle or triangle. For a sunrise, try a gold circle against a dark sky. Drag inside the frame to size it or tap to place it. Leave room above and to the right for movement.
3. **Name it.** In **Objects in this scene**, click a name such as `@circle1` and rename it `@sun`. Select an object to locate it on the canvas. Drag to move it.
4. **Animate.** Open the empty script editor. Type the numbered example or choose **Try example**. Follow **Your turn** to add or change a line. Choose **Run script** to check your edit. Running the unchanged example previews the motion and leaves the exercise open.
5. **Keep your work.** Drafts last for this session. **Keep on board** copies the scene and last checked draft to your board. Everyone in a shared room sees this edit. Export a temporary demo board before leaving it.

**Read a line before you type**

The first word is the instruction. A space separates it from each setting.
Write each setting as `key=value`, without spaces around `=`. The key tells
you what the value controls. For example, `ms=2000` means 2,000 milliseconds,
or two seconds. Change the value to change the timing.

An instruction such as `object` describes what you want to control. Its
`id` picks one specific item. In `object id=@circle1` the name `@circle1`
points to a drawing you made. Draw another circle and it gets its own name,
`@circle2`. Renaming one to `@sun` leaves its shape unchanged.

Use one instruction per line. Put settings in any order, with `words=` last
for text that can span several words. The patterns below show placeholders
like `ms=time`. Replace `time` with a number or a variable you have defined.
Motion keys start from the original pose unless you specify a change.
The defaults are `scale=1 turn=0 x=0 y=0 curve=smooth`.

The examples below use `@frame1` for the frame, `@circle1` and `@circle2` for
two shapes, `@label1` for text and `@frame2` for a second frame. The
interactive guide substitutes your names. Type `@` for suggestions and
press Tab to complete a name. Square brackets mark optional parts.

With several shapes in the first frame, use **Example shape** to choose which
one the guide uses. Your draft stays intact. **Copy example** lets you reuse
the starting code while working on a change. Try different names, timings
and paths. The lesson checks the result of your script.

| Section | Start here |
| --- | --- |
| First movement | [Make an object move](https://e6qu.github.io/e6paint/#demo/lesson/1) |
| Timing and layers | [Hold a pose](https://e6qu.github.io/e6paint/#demo/lesson/5) |
| Events and narration | [Reveal a label](https://e6qu.github.io/e6paint/#demo/lesson/9) |
| Generating motion | [Reuse a number](https://e6qu.github.io/e6paint/#demo/lesson/12) |
| Camera effects and linked scenes | [Skew the view](https://e6qu.github.io/e6paint/#demo/lesson/15) |
| Canvas editing | [Change a key by dragging](https://e6qu.github.io/e6paint/#demo/lesson/18) |
| Shader color | [Animate a color](https://e6qu.github.io/e6paint/#demo/lesson/19) · [Blend a sunset](https://e6qu.github.io/e6paint/#demo/lesson/20) |
| Light and opacity | [Light a lantern](https://e6qu.github.io/e6paint/#demo/lesson/21) · [Cut a window](https://e6qu.github.io/e6paint/#demo/lesson/22) |
| Patterns | [Move a wave](https://e6qu.github.io/e6paint/#demo/lesson/23) · [Paint clouds](https://e6qu.github.io/e6paint/#demo/lesson/24) |

Press **Ctrl/Cmd + Enter** to run a draft. Outside the editor, Space pauses
or resumes playback and the arrow keys change lessons. Drag the time slider
to inspect a pose. On desktop, click a diamond to jump to a keyframe.
With reduced motion on, use the slider or the linked scene arrow.

You can work in either direction. Pause a preview or scrub to a time, then
drag a shape. The editor adds a `position` line at that time. Drag again
to revise it. Use **Undo drag** to return to the previous draft.
[Learn how position keys work](#move-an-object-while-paused).

## First movement

### Move your first object

Write one command per line, then its settings as key=value. Use id to choose a frame or shape by name. The after command takes time in milliseconds (ms). Move right with x or down with y. A value of 0.2 means 20% of the frame.

**Syntax** `frame id=@sceneName` / `object id=@shapeName` / `after ms=time [x=widths] [y=heights]`

```text
frame id=@frame1
object id=@circle1
after ms=2000 x=0.2
```

**Your turn** Make the shape rise. Replace x with y and give it a negative value. Try a different height or duration.

**Replace line 3**

```text
after ms=2000 y=-0.2
```

**Watch** The shape rises by a fifth of the frame height in two seconds. Try doubling ms. The same movement takes twice as long.

### Move the camera

Camera changes the view. A keyframe sets a pose at a moment. The ms on at counts from the start. A scale of 1 fits the frame, 2 doubles the view and 0.8 pulls back.

**Syntax** `camera` / `at ms=time scale=zoom`

```text
frame id=@frame1
camera
at ms=0
at ms=3000 scale=0.8
```

**Your turn** Zoom in. Change the scale on the last key from 0.8 to a number above 1.

**Replace line 4**

```text
at ms=3000 scale=2
```

**Watch** Change ms to adjust the timing and scale to adjust the zoom. A zoom of 1 fits the frame and 2 doubles its apparent size. The object itself remains unchanged.

### Choose a point of interest

The camera aims at a point measured from the frame center. Positive x looks right and positive y looks down. The artwork appears to move the other way.

**Syntax** `after ms=time scale=zoom x=widths y=heights`

```text
frame id=@frame1
camera
after ms=2500 scale=2
```

**Your turn** Aim at a detail. Change X or Y from zero to a fraction of the frame.

**Replace line 3**

```text
after ms=2500 scale=2 x=0.2 y=-0.1
```

**Watch** The sample edit looks right by one fifth of the frame width and up by one tenth of the height. Reverse one sign to see the difference.

### Turn the view

Turn rotates the camera in degrees. Positive values turn clockwise. Zoom in a little to keep the corners filled.

**Syntax** `after ms=time scale=zoom turn=degrees`

```text
frame id=@frame1
camera
after ms=3000 scale=1.6
```

**Your turn** Add a turn during the zoom. Change turn to a nonzero angle.

**Replace line 3**

```text
after ms=3000 scale=1.6 turn=25
```

**Watch** Scrub halfway. Both zoom and rotation have changed. Try a negative angle to reverse the turn.

## Timing and layers

### Hold a pose

At measures time from the scene start. After adds time to the last key on this track. Wait holds the previous pose. Omitted offsets return to zero on a new motion key.

**Syntax** `at ms=time y=heights` / `wait ms=duration` / `after ms=duration`

```text
frame id=@frame1
object id=@circle1
at ms=1000 y=-0.2
after ms=1500
```

**Your turn** Pause at the top. Insert a wait between the two movements.

**Add after line 3**

```text
wait ms=1000
```

**Watch** The object holds from one to two seconds. The final key is at 3.5 seconds. Only the time is relative. The last key returns the object to its original position.

### Shape the speed

Curve sets how you approach the key. Linear is steady, in accelerates, out brakes and smooth does both. Hold jumps at the key.

**Syntax** `after ms=time x=widths curve=style`

```text
frame id=@frame1
object id=@circle1
after ms=1200 x=0.2 curve=linear
after ms=1200 curve=linear
```

**Your turn** Make the return feel different. Change the last curve from linear to out, in, smooth or hold.

**Replace line 4**

```text
after ms=1200 curve=out
```

**Watch** Compare the outward and return trips. If you omit the curve you get smooth. Try hold for a sudden jump.

### Run two tracks together

A track is a sequence of keys for a camera or object. Each new track starts at zero. They all play together.

**Syntax** `camera` / `object id=@name` / `after ms=time y=heights curve=style`

```text
frame id=@frame1
camera
after ms=4000 scale=1.4
```

**Your turn** Move your shape while the camera zooms. Add an object track and its first key.

**Add after line 3**

```text
object id=@circle1
after ms=2000 y=-0.2 curve=linear
```

**Watch** The object finishes first. Its last pose holds while the camera continues. Try matching their durations.

### Choose a pivot

Draw a second shape. List both names separated by a comma with no spaces. The first is the pivot. Give them room to turn.

**Syntax** `group ids=@pivot,@other`

```text
frame id=@frame1
object id=@circle1
after ms=5000 turn=360 curve=linear
```

**Your turn** Turn both shapes together. Replace object with group and list both names, pivot first.

**Replace line 2**

```text
group ids=@circle1,@circle2
```

**Watch** Swap the names and run again. The center of rotation changes. An object can only belong to one motion track per script.

## Events and narration

### Reveal a label

Events use absolute time in milliseconds. Hide and show control visibility. Text changes a label. Color uses six hexadecimal digits. A cue names a moment. At the same time, instructions run in written order.

**Syntax** `hide id=@name ms=time` / `text id=@name ms=time words=label` / `color id=@name ms=time hex=RRGGBB` / `show id=@name ms=time` / `cue ms=time words=title`

```text
frame id=@frame1
hide id=@label1 ms=0
text id=@label1 ms=1500 words=High tide
show id=@label1 ms=1500
cue ms=3500 words=Finish
```

**Your turn** Change a color before the reveal. Insert a color event before show.

**Add after line 3**

```text
color id=@circle1 ms=1500 hex=52E4D1
```

**Watch** Scrub across the reveal. Color takes six hex digits for RGB or eight for alpha followed by RGB. Leave off the hash. The last cue gives the audience time to read.

### Count down

Caption puts words on the screen. Omit words to clear it. Timer turns a text object into a clock. Start and end are milliseconds. From and to are readings in whole seconds.

**Syntax** `caption ms=time [words=message]` / `timer id=@label start=ms end=ms from=seconds to=seconds`

```text
frame id=@frame1
caption ms=0 words=Watch the clock
caption ms=3000 words=Dawn
caption ms=4500
```

**Your turn** Make the label count down. Insert a timer with two times in milliseconds and two readings in seconds.

**Add after line 2**

```text
timer id=@label1 start=0 end=3000 from=-3 to=0
```

**Watch** A caption with no words clears it. Try different start and end readings to count up.

### Guide the audience

A cue names a moment you can jump to. Set state to on or off to show or hide an inset of the whole frame with the current view outlined.

**Syntax** `cue ms=time words=title` / `locator ms=time state=on`

```text
frame id=@frame1
cue ms=0 words=Wide
camera
wait ms=1000
after ms=2500 scale=3 curve=out
wait ms=1000
cue ms=3500 words=Detail
```

**Your turn** Show the overview during the zoom. Switch the locator on. Add a second line to hide it at the end.

**Add after line 7**

```text
locator ms=1000 state=on
locator ms=4500 state=off
```

**Watch** Open the pin menu to visit Detail. The inset shows how much of the original scene is visible.

## Generating motion

### Set a tempo

Let stores a number under a name. Define it before using it. Use * for multiplication and keep arithmetic together without spaces. A hash starts a comment.

**Syntax** `let name=variable value=number` / `after ms=expression y=heights`

```text
frame id=@frame1
let name=beat value=600
# Rise, pause, return
object id=@circle1
after ms=1200 y=-0.2
wait ms=beat
after ms=1200
```

**Your turn** Make the rise last two beats. Replace the fixed duration with a calculation using beat.

**Replace line 5**

```text
after ms=beat*2 y=-0.2
```

**Watch** Change beat to 800. The rise and pause stretch, while the return still takes 1,200 milliseconds.

### Trace a path with math

Repeat generates keys before playback. The counter i starts at zero. End closes the block. The angle a is in degrees. Cosine and sine produce horizontal and vertical positions.

**Syntax** `repeat count=steps` / `let name=x value=(cos(a)-1)*radius` / `let name=y value=sin(a)*radius` / `end`

```text
frame id=@frame1
let name=steps value=8
object id=@circle1
repeat count=steps
  let name=a value=(i+1)*360/steps
  let name=x value=i*0.02
  let name=y value=0
  after ms=4800/steps x=x y=y curve=linear
end
```

**Your turn** Bend the straight path into an ellipse. Use cosine for X and sine for Y inside the repeat block.

**Replace lines 6–7**

```text
  let name=x value=(cos(a)-1)*0.12
  let name=y value=sin(a)*0.18
```

**Watch** With the curved path in place, try 16 steps. The path becomes smoother and the duration stays at 4.8 seconds. Use a step count that gives whole milliseconds.

### Reverse on each pass

Loop controls playback of the entire scene. Repeat restarts from the first pose. Pingpong alternates directions. Once stops after one pass.

**Syntax** `loop mode=repeat`

```text
frame id=@frame1
loop mode=repeat
object id=@circle1
after ms=2400 x=0.2 curve=smooth
```

**Your turn** Reverse on alternate passes. Change the playback mode from repeat to pingpong.

**Replace line 2**

```text
loop mode=pingpong
```

**Watch** Compare loop mode=repeat with loop mode=pingpong. A repeat block creates keys. A playback loop reuses the keys you already have.

## Camera effects and linked scenes

### Skew a close-up

Shear skews the view horizontally after rotation. The ratio is horizontal displacement per vertical unit. Zero is upright. Use values from minus two to two.

**Syntax** `after ms=time scale=zoom turn=degrees shear=ratio`

```text
frame id=@frame1
camera
after ms=2400 scale=1.8 turn=12 curve=smooth
wait ms=600
after ms=1800
```

**Your turn** Skew the close-up. Add shear with a nonzero ratio to the first move. Keep the final pose upright.

**Replace line 3**

```text
after ms=2400 scale=1.8 turn=12 curve=smooth shear=0.4
```

**Watch** Reverse the sign of shear. The scene leans the other way even when the camera turns in the same direction.

### Travel through a nested scene

Dive repeats a view inside itself. Out reverses it. Start centered at 1× with no turn. End at 2× or more inside the frame with a whole number of turns. Both endpoints need zero shear.

**Syntax** `loop mode=dive` / `at ms=time scale=zoom turn=degrees`

```text
frame id=@frame1
loop mode=once
camera
at ms=0
at ms=2500 scale=2 turn=18 x=0.08 y=-0.04 curve=linear
at ms=5000 scale=4 x=0.1 curve=linear
```

**Your turn** Continue through the nested frame. Replace once with dive or out.

**Replace line 2**

```text
loop mode=dive
```

**Watch** Try loop mode=out for the reverse journey. The time slider moves toward zero.

### Direct a two-scene film

Next names the frame to enter after one pass. Create another frame and draw its contents. Use once for a linked scene.

**Syntax** `next id=@frame`

```text
frame id=@frame1
loop mode=once
cue ms=0 words=Begin
object id=@circle1
after ms=4000 y=-0.2 curve=linear
camera
after ms=4000 scale=1.5
cue ms=3500 words=Horizon
```

**Your turn** Connect your two scenes. Add next with the name of your second frame.

**Add after line 8**

```text
next id=@frame2
```

**Watch** Let the scene finish or use the linked scene arrow. The second frame holds the artwork you drew. To extend your film, keep it on the board and add a script to the second frame through Camera moves.

## Canvas editing

### Move an object while paused

Position places a key at an absolute time. The offsets are fractions of the frame measured from the original drawing. A position key keeps the sampled size and turn. Dragging a group member moves the group.

**Syntax** `position id=@name ms=time x=widths y=heights`

```text
frame id=@frame1
object id=@circle1
after ms=3000 x=0.25
```

**Your turn** Bend the path. Scrub between the start and end, then drag the shape up or down. You can also add a position line by hand.

**Add after line 3**

```text
position id=@circle1 ms=1500 x=0.125 y=-0.2
```

**Watch** Scrub through the bend. Drag at the same time to revise the key, or try a second time for another bend. The original drawing and final key stay in place.

## Shader workshop

### Animate a color

A shader is a tiny program that picks a color for each pixel inside a shape. Start with a rectangle and change its blue channel over four seconds.

**Steps**

1. `vec3` returns red, green and blue in that order. Each goes from 0 to 1.
2. `uv.x` rises from left to right. It controls red here. Green follows uv.y from bottom to top.
3. `progress` runs from 0 to 1 over the shader interval. Use it for blue to change the whole image over time.

**Syntax** `shader id=@shape start=0 end=4000` / `return vec3(red, green, blue);` / `end`

```text
frame id=@frame1
loop mode=repeat
shader id=@circle1 start=0 end=4000
float blue = 0.3;
return vec3(uv.x, uv.y, blue);
end
```

**Your turn** Replace the fixed blue value with progress. Run the shader and drag the time slider.

**Replace line 4**

```text
float blue = progress;
```

**Watch** Scrub from 0 to 3 seconds. The bottom left changes from black to blue. The red and green gradients stay in place.

### Blend a sunset

Turn a left-to-right blend into a sky with a warm horizon and a violet top.

**Steps**

1. `float t` names a number. The same number can steer several color channels.
2. `mix(a, b, t)` gives a at 0, b at 1 and an equal blend at 0.5.
3. `uv.y` is 0 at the bottom and 1 at the top. Use it instead of uv.x to rotate the blend.

**Syntax** `mix(start, finish, amount)`

```text
frame id=@frame1
shader id=@circle1 start=0 end=4000
float t = uv.x;
float red = mix(1.0, 0.24, t);
float blue = mix(0.12, 0.9, t);
return vec3(red, 0.25, blue);
end
```

**Your turn** Blend vertically with uv.y. Look for an orange lower edge.

**Replace line 3**

```text
float t = uv.y;
```

**Watch** The top and bottom now differ in color. Try 1.0 - uv.y to put the warm color at the top.

### Light a lantern

Turn a bright stripe into a soft pool of light by measuring distance from the center.

**Steps**

1. `p.x` is zero on the center line. abs removes the sign so the left and right sides match.
2. `length(p.x, p.y)` measures distance in both directions. The center is zero and circles stay round on a wide shape.
3. `smoothstep` softens the transition between two distances. Subtract it from 1 to make the center bright.

**Syntax** `length(x, y)` / `smoothstep(inner, outer, distance)`

```text
frame id=@frame1
shader id=@circle1 start=0 end=4000
float d = abs(p.x);
float glow = 1.0 - smoothstep(0.1, 0.95, d);
return vec3(0.1 + 0.9 * glow, 0.8 * glow, 0.24);
end
```

**Your turn** Use length with both coordinates to make the light round.

**Replace line 3**

```text
float d = length(p.x, p.y);
```

**Watch** The bright stripe becomes a disk. Lower 0.95 to shrink its halo or increase 0.1 to widen the bright core.

### Cut a window

Let the background show through the center of a shape. Its outline stays in place.

**Steps**

1. `vec4` adds a fourth value called alpha. Zero is transparent and one is opaque.
2. `d` measures distance from the center. Use it to decide which pixels to hide.
3. `smoothstep(0.42, 0.48, d)` returns 0 inside the hole and 1 outside it. The small gap softens the rim.

**Syntax** `return vec4(red, green, blue, alpha);`

```text
frame id=@frame1
shader id=@circle1 start=0 end=4000
float d = length(p.x, p.y);
float alpha = 1.0;
return vec4(0.12, 0.86, 0.74, alpha);
end
```

**Your turn** Make alpha depend on distance. Cut out the middle with a soft edge.

**Replace line 4**

```text
float alpha = smoothstep(0.42, 0.48, d);
```

**Watch** The frame shows through the center. Change the second number to 0.9 to see a softer edge.

### Move a wave

Slide a repeating pattern across the surface while its shape stays still.

**Steps**

1. `sin` repeats between -1 and 1. Multiplying p.x by 12 repeats the wave across the shape.
2. `0.5 + 0.5 * sin` brings that range into 0 to 1. Red rises as blue falls.
3. `2.0 * pi` is one full cycle. Subtract a fraction of that cycle using progress to move the bands to the right.

**Syntax** `sin(position - 2.0 * pi * progress)`

```text
frame id=@frame1
loop mode=repeat
shader id=@circle1 start=0 end=4000
float wave = 0.5 + 0.5 * sin(12.0 * p.x);
return vec3(wave, uv.y, 1.0 - wave);
end
```

**Your turn** Move the bands by subtracting a phase that depends on progress inside sin.

**Replace line 4**

```text
float wave = 0.5 + 0.5 * sin(12.0 * p.x - 2.0 * pi * progress);
```

**Watch** Follow one red stripe for a second. Change the minus to a plus to reverse its direction. Double 12 to fit twice as many bands.

### Paint clouds

Give a smooth blue sky the uneven edges and fine detail of clouds.

**Steps**

1. `noise(x, y)` samples a field of numbers. Nearby pixels have similar values.
2. `fbm(x, y)` combines several scales of noise. Large patches gain smaller details.
3. `smoothstep` turns the field into cloud cover. The mix calls use it to blend blue sky with white.

**Syntax** `fbm(x, y)` / `noise(x, y)`

```text
frame id=@frame1
shader id=@circle1 start=0 end=4000
float mist = uv.y;
float cloud = smoothstep(0.35, 0.72, mist);
float red = mix(0.08, 1.0, cloud);
float green = mix(0.38, 1.0, cloud);
return vec3(red, green, 0.98);
end
```

**Your turn** Sample noise or fbm with both coordinates to break up the straight horizon.

**Replace line 3**

```text
float mist = fbm(3.0 * p.x, 3.0 * p.y);
```

**Watch** Change both 3s to 6 for smaller clouds. Choose Keep on board to copy your scene, or open Fill style on a board shape to build a stack of shaders.
