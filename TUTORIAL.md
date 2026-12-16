# Build your first animated scene

[Start on an empty canvas](https://e6qu.github.io/e6paint/#demo/lesson/1). Click the book beside Templates to open the same workshop from the board. On a phone, open Templates and tap the book. Practice runs in a separate document. You make every frame and object. Each lesson has a working example, a small change to make and the syntax for that change. The lesson menu lets you revisit your work and skip ahead. A link shares the lesson number only.

## Before you write a script

1. **Make a frame.** Pick a background color and create a frame. A frame sets the edges of a shot. The area inside it is your stage. The dotted work surface outside the frame will never appear in the film.
2. **Draw an object.** Pick a circle, a rectangle or a triangle. Pick a contrasting color and drag inside the frame to size the shape, or tap to place one. Leave some room above it and to its right. For example, draw a gold circle in a dark blue sky. This could become a rising sun.
3. **Inspect your work.** Look at the objects list. Each item has a script name starting with @. Click a name to rename it. For example, change @circle to @sun. Select an object to find it on the canvas. Drag to move it. You can draw more objects or undo a change.
4. **Animate.** Open the script editor. It starts empty. Type one line at a time or choose **Try example** to preview a working script in the empty editor. Compare it with the numbered example. Follow **Your turn** to add or change a line, then choose **Run script**. The unchanged example previews the starting point. Only your edit can meet the goal. Return to the drawing tools whenever you want to change the scene.
5. **Keep your work.** Drafts last for this session. Use Keep on board to copy your scene and last checked draft to the real board. In a shared room that is a shared edit. Export a temporary demo board before leaving it.

The examples use @stage for the first frame, @circle and @partner for two shapes, @label for text and @destination for the second frame. The guide uses the names of the objects you drew. Type @ to see suggestions and press Tab to complete a name. Replace ms with a time in milliseconds. Square brackets mark optional parts. The sample edit is one possibility. Try your own values, wording and timing.

| Section | Start here |
| --- | --- |
| First movement | [Make an object move](https://e6qu.github.io/e6paint/#demo/lesson/1) |
| Timing and layers | [Hold a pose](https://e6qu.github.io/e6paint/#demo/lesson/5) |
| Events and narration | [Reveal a label](https://e6qu.github.io/e6paint/#demo/lesson/9) |
| Generating motion | [Reuse a number](https://e6qu.github.io/e6paint/#demo/lesson/12) |
| Camera effects and linked scenes | [Skew the view](https://e6qu.github.io/e6paint/#demo/lesson/15) |

Use Space to pause or continue and the arrow keys to change lessons outside the text editor. Ctrl/Cmd + Enter runs your draft. Drag the time slider to inspect a pose. On desktop click a diamond to jump to a key. With reduced motion on, use the slider or the linked scene arrow. [Full language reference](ANIMATION.md#reference).

## First movement

### Move your first object

A script is a list of instructions. Write one per line. Name the frame, choose the object, then say where it should end up. The example moves right in two seconds.

```text
frame @stage
object @circle
after 2000 1 0 0.2 0
```

**Your turn** Make the shape rise. Give Y a negative value. Set X to zero for a straight path.

**Syntax** `after ms scale degrees x y`

**Replace line 3**

```text
after 2000 1 0 0 -0.2
```

**Watch** With the sample edit, the final line means take 2 seconds, keep the same size, turn zero degrees, move zero sideways and rise one fifth of the frame height. Try a slower rise. A thousand milliseconds make one second.

### Move the camera

The camera is the view into your scene. A keyframe describes a pose at one moment. This camera starts at 1× and pulls back to 0.8×.

```text
frame @stage
camera
at 0 1 0 0 0
at 3000 0.8 0 0 0
```

**Your turn** Zoom in. Change the scale on the last key from 0.8 to a number above 1.

**Syntax** `at ms scale degrees x y`

**Replace line 4**

```text
at 3000 2 0 0 0
```

**Watch** The first number after at is the time in milliseconds. The next is zoom. A zoom of 1 fits the frame and 2 doubles its apparent size. The object itself remains unchanged.

### Choose a point of interest

X measures horizontal movement in frame widths. Y measures vertical movement in frame heights. Positive X looks right and positive Y looks down. The artwork appears to move the other way.

```text
frame @stage
camera
after 2500 2 0 0 0
```

**Your turn** Aim at a detail. Change X or Y from zero to a fraction of the frame.

**Syntax** `after ms scale degrees x y`

**Replace line 3**

```text
after 2500 2 0 0.2 -0.1
```

**Watch** The sample edit looks right by one fifth of the frame width and up by one tenth of the height. Reverse one sign to see the difference.

### Turn the view

The third value after a key instruction is the angle in degrees. Positive turns clockwise. Zoom in a little to keep the corners filled as you turn.

```text
frame @stage
camera
after 3000 1.6 0 0 0
```

**Your turn** Add a turn during the zoom. Change the degrees value to a nonzero angle.

**Syntax** `after ms scale degrees x y`

**Replace line 3**

```text
after 3000 1.6 25 0 0
```

**Watch** Scrub halfway. Both zoom and rotation have changed. Try a negative angle to reverse the turn.

## Timing and layers

### Hold a pose

At uses time from the beginning of the scene. After adds time to the last key on this track. Wait keeps the current pose for the duration you give it.

```text
frame @stage
object @circle
at 1000 1 0 0 -0.2
after 1500 1 0 0 0
```

**Your turn** Pause at the top. Insert a wait between the two movements.

**Syntax** `wait ms`

**Add after line 3**

```text
wait 1000
```

**Watch** The object holds from one to two seconds. The final key is at 3.5 seconds. Only the time is relative. The last two zeros return the object to its original position.

### Shape the speed

A curve at the end of a key controls the approach to it. Linear is steady, in accelerates, out brakes and smooth does both. Hold jumps at the key.

```text
frame @stage
object @circle
after 1200 1 0 0.2 0 linear
after 1200 1 0 0 0 linear
```

**Your turn** Make the return feel different. Change the last curve from linear to out, in, smooth or hold.

**Syntax** `after ms scale degrees x y curve`

**Replace line 4**

```text
after 1200 1 0 0 0 out
```

**Watch** Compare the outward and return trips. If you omit the curve you get smooth. Try hold for a sudden jump.

### Run two tracks together

A track is the sequence of keys for a camera or object. Each new track starts its own clock at zero. They all play together.

```text
frame @stage
camera
after 4000 1.4 0 0 0
```

**Your turn** Move your shape while the camera zooms. Add an object track and its first key.

**Syntax** `object @name` / `after ms scale degrees x y [curve]`

**Add after line 3**

```text
object @circle
after 2000 1 0 0 -0.2 linear
```

**Watch** The object finishes first. Its last pose holds while the camera continues. Try matching their durations.

### Choose a pivot

Draw another shape beside your first. Two objects can share one track. The first object in a group is the pivot. Give them room to turn.

```text
frame @stage
object @circle
after 5000 1 360 0 0 linear
```

**Your turn** Turn both shapes together. Replace object with group and list both names, pivot first.

**Syntax** `group @pivot @other`

**Replace line 2**

```text
group @circle @partner
```

**Watch** Swap the names and run again. The center of rotation changes. An object can only belong to one motion track per script.

## Events and narration

### Reveal a label

Add text to your scene. Events change what people see at a precise time. They always use milliseconds from the scene start, even after a wait. Events at one time run in written order.

```text
frame @stage
hide @label 0
text @label 1500 High tide
show @label 1500
cue 3500 Finish
```

**Your turn** Change a color before the reveal. Insert a color event before show.

**Syntax** `color @name ms RRGGBB`

**Add after line 3**

```text
color @circle 1500 52E4D1
```

**Watch** Scrub across the reveal. Color takes six hex digits for RGB or eight for alpha followed by RGB. Leave off the hash. The last cue gives the audience time to read.

### Count down

Turn a text object into a clock. Timer takes two timestamps in milliseconds, followed by start and end readings in whole seconds. A caption stays fixed to the screen.

```text
frame @stage
caption 0 Watch the clock
caption 3000 Dawn
caption 4500
```

**Your turn** Make the label count down. Insert a timer with two times in milliseconds and two readings in seconds.

**Syntax** `timer @name startMs endMs fromSeconds toSeconds`

**Add after line 2**

```text
timer @label 0 3000 -3 0
```

**Watch** A caption with no words clears it. Try different start and end readings to count up.

### Guide the audience

A cue names a moment you can jump to. A locator shows the whole frame with the current view outlined during a close-up.

```text
frame @stage
cue 0 Wide
camera
wait 1000
after 2500 3 0 0 0 out
wait 1000
cue 3500 Detail
```

**Your turn** Show the overview during the zoom. Switch the locator on. Add a second line to hide it at the end.

**Syntax** `locator ms on` / `locator ms off`

**Add after line 7**

```text
locator 1000 on
locator 4500 off
```

**Watch** Open the pin menu to visit Detail. The inset shows how much of the original scene is visible.

## Generating motion

### Set a tempo

Let gives a number a name. Define it before using it. Keep arithmetic together without spaces. The hash sign starts a comment.

```text
frame @stage
let beat 600
# Rise, pause, return
object @circle
after 1200 1 0 0 -0.2
wait beat
after 1200 1 0 0 0
```

**Your turn** Make the rise last two beats. Replace the fixed duration with a calculation using beat.

**Syntax** `after expression scale degrees x y`

**Replace line 5**

```text
after beat*2 1 0 0 -0.2
```

**Watch** Change beat to 800. The rise and pause stretch, while the return still takes 1,200 milliseconds.

### Trace a path with math

Repeat generates keys before playback. The counter i starts at zero. End closes the block. Sine and cosine take degrees and can place the object along an ellipse.

```text
frame @stage
let steps 8
object @circle
repeat steps
  let a (i+1)*360/steps
  let x i*0.02
  let y 0
  after 4800/steps 1 0 x y linear
end
```

**Your turn** Bend the straight path into an ellipse. Use cosine for X and sine for Y inside the repeat block.

**Syntax** `let x (cos(angle)-1)*radiusX` / `let y sin(angle)*radiusY`

**Replace lines 6–7**

```text
  let x (cos(a)-1)*0.12
  let y sin(a)*0.18
```

**Watch** With the curved path in place, try 16 steps. The path becomes smoother and the duration stays at 4.8 seconds. Use a step count that gives whole milliseconds.

### Reverse on each pass

Loop controls playback of the entire scene. Repeat restarts from the first pose. Pingpong alternates directions. Once stops after one pass.

```text
frame @stage
loop repeat
object @circle
after 2400 1 0 0.2 0 smooth
```

**Your turn** Reverse on alternate passes. Change the playback mode from repeat to pingpong.

**Syntax** `loop mode`

**Replace line 2**

```text
loop pingpong
```

**Watch** Compare loop repeat with loop pingpong. A repeat block creates keys. A playback loop reuses the keys you already have.

## Camera effects and linked scenes

### Skew a close-up

Shear skews the camera horizontally after rotation. Its value is horizontal displacement per vertical unit. Zero is upright. Use values from minus two to two.

```text
frame @stage
camera
after 2400 1.8 12 0 0 smooth
wait 600
after 1800 1 0 0 0
```

**Your turn** Skew the close-up. Add shear and a nonzero ratio to the first move. Keep the final pose upright.

**Syntax** `after ms scale degrees x y [curve] shear ratio`

**Replace line 3**

```text
after 2400 1.8 12 0 0 smooth shear 0.4
```

**Watch** Reverse the sign of shear. The scene leans the other way even when the camera turns in the same direction.

### Travel through a nested scene

Dive repeats a view inside itself. Start centered at 1× with no turn. End at 2× or more inside the frame with a whole number of turns. Both endpoints need zero shear.

```text
frame @stage
loop once
camera
at 0 1 0 0 0
at 2500 2 18 0.08 -0.04 linear
at 5000 4 0 0.1 0 linear
```

**Your turn** Continue through the nested frame. Replace once with dive or out.

**Syntax** `loop mode`

**Replace line 2**

```text
loop dive
```

**Watch** Try loop out for the reverse journey. The time slider moves toward zero.

### Direct a two-scene film

Create another frame and draw its contents. Next tells the presentation where to go after one pass. Each frame has its own objects and names.

```text
frame @stage
loop once
cue 0 Begin
object @circle
after 4000 1 0 0 -0.2 linear
camera
after 4000 1.5 0 0 0
cue 3500 Horizon
```

**Your turn** Connect your two scenes. Add next with the name of your second frame.

**Syntax** `next @frame`

**Add after line 8**

```text
next @destination
```

**Watch** Let the scene finish or use the linked scene arrow. The second frame holds the artwork you drew. To extend your film, keep it on the board and add a script to the second frame through Camera moves.
