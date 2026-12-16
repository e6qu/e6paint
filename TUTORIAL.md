# Build your first animated scene

[Start on an empty canvas](https://e6qu.github.io/e6paint/#demo/lesson/1). Click the book beside Templates to open the same workshop from the board. On a phone, open Templates and tap the book. Practice runs in a separate document. Nothing is drawn or scripted for you. The lesson menu lets you revisit your work and skip ahead. A link shares the lesson number only.

## Before you write a script

1. **Make a frame.** Pick a background color and create a frame. A frame sets the edges of a shot. The area inside it is your stage. The dotted work surface outside the frame will never appear in the film.
2. **Draw an object.** Pick a circle, a rectangle or a triangle. Pick a contrasting color and drag inside the frame to size the shape, or tap to place one. Leave some room above it. For example, draw a gold circle in a dark blue sky. This could become a rising sun.
3. **Inspect your work.** Look at the objects list. The frame and your shape each have an ID, a number the script uses to identify one element. Select an object to find it on the canvas. Drag to move it. You can draw more objects or undo a change.
4. **Animate.** Open the script editor. It starts empty. Type one line at a time. The guide explains what to write next. Use Run to preview. Change a number and run again. Return to the drawing tools whenever you want to change the scene.
5. **Keep your work.** Drafts last for this session. Use Keep on board to copy your scene and last checked draft to the real board. In a shared room that is a shared edit. Export a temporary demo board before leaving it.

In the examples, 1 means the first frame, 2 and 3 are shapes, 4 is a text object and 6 is the second frame. Your actual numbers can differ. The in-app guide uses your IDs. Examples are for reading. Write your own values, wording and timings. You can check a different solution if it achieves the lesson goal.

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

A script is a list of instructions. Write one per line. Name the frame, choose the object, then say where it should end up. The motion starts from the position you drew.

**Build** Move your shape up. Give it a negative final Y offset and a positive duration.

```text
frame 1
object 2
after 2000 1 0 0 -0.2
```

**Watch** The final line means take 2 seconds, keep the same size, turn zero degrees, move zero sideways and rise one fifth of the frame height. Try a slower rise. A thousand milliseconds make one second.

### Move the camera

The camera is the view into your scene. A keyframe describes a pose at one moment. Give the camera a starting key and a closer ending key. Everything in the frame appears larger.

**Build** Set a starting view at time zero, then zoom in with a second key.

```text
frame 1
camera
at 0 1 0 0 0
at 3000 2 0 0 0
```

**Watch** The first number after at is the time in milliseconds. The next is zoom. A zoom of 1 fits the frame and 2 doubles its apparent size. The object itself remains unchanged.

### Choose a point of interest

X measures horizontal movement in frame widths. Y measures vertical movement in frame heights. Positive X looks right and positive Y looks down. The artwork appears to move the other way.

**Build** Aim the camera away from the center. Pick offsets that bring an object into focus.

```text
frame 1
camera
after 2500 2 0 0.2 -0.1
```

**Watch** The example looks right by one fifth of the frame width and up by one tenth of the height. Reverse one sign to see the difference.

### Turn the view

The third value after a key instruction is the angle in degrees. Positive turns clockwise. Zoom in a little to keep the corners filled as you turn.

**Build** Rotate your camera while moving toward a detail.

```text
frame 1
camera
after 3000 1.6 25 0 0
```

**Watch** Scrub halfway. Both zoom and rotation have changed. Try a negative angle to reverse the turn.

## Timing and layers

### Hold a pose

At uses time from the beginning of the scene. After adds time to the last key on this track. Wait keeps the current pose for the duration you give it.

**Build** Move, pause with wait and move again on the same track.

```text
frame 1
object 2
at 1000 1 0 0 -0.2
wait 1000
after 1500 1 0 0 0
```

**Watch** The object holds from one to two seconds. The final key is at 3.5 seconds. Only the time is relative. The last two zeros return the object to its original position.

### Shape the speed

A curve at the end of a key controls the approach to it. Linear is steady, in accelerates, out brakes and smooth does both. Hold jumps at the key.

**Build** Give two movements different curves and compare the results.

```text
frame 1
object 2
after 1200 1 0 0.2 0 linear
after 1200 1 0 0 0 out
after 1200 1 0 0.2 0 in
after 1200 1 0 0 0 hold
```

**Watch** Compare the outward and return trips. If you omit the curve you get smooth. Try replacing the final jump with a glide.

### Run two tracks together

A track is the sequence of keys for a camera or object. Each new track starts its own clock at zero. They all play together.

**Build** Move the camera and animate an object at the same time.

```text
frame 1
camera
after 4000 1.4 0 0 0
object 2
after 2000 1 0 0 -0.2 linear
```

**Watch** The object finishes first. Its last pose holds while the camera continues. Try matching their durations.

### Choose a pivot

Draw another shape beside your first. Two objects can share one track. The first object in a group is the pivot. Give them room to turn.

**Build** Rotate a group of two shapes. Choose the center by writing its ID first.

```text
frame 1
group 2 3
after 5000 1 360 0 0 linear
```

**Watch** Swap the IDs and run again. The center of rotation changes. An object can only belong to one motion track per script.

## Events and narration

### Reveal a label

Add text to your scene. Events change what people see at a precise time. They always use milliseconds from the scene start, even after a wait. Events at one time run in written order.

**Build** Hide your label, change its words and a color, then show the label later.

```text
frame 1
hide 4 0
text 4 1500 High tide
color 2 1500 52E4D1
show 4 1500
cue 3500 Finish
```

**Watch** Scrub across the reveal. Color takes six hex digits for RGB or eight for alpha followed by RGB. Leave off the hash. The last cue gives the audience time to read.

### Count down

Turn a text object into a clock. Timer takes two timestamps in milliseconds, followed by start and end readings in whole seconds. A caption stays fixed to the screen.

**Build** Count up or down on your label and add a caption.

```text
frame 1
caption 0 Watch the clock
timer 4 0 3000 -3 0
caption 3000 Dawn
caption 4500
```

**Watch** A caption with no words clears it. Change the start reading and see how the same duration can cover a different interval.

### Guide the audience

A cue names a moment you can jump to. A locator shows the whole frame with the current view outlined during a close-up.

**Build** Add a named cue and show the scene inset during a camera move.

```text
frame 1
cue 0 Wide
camera
wait 1000
after 2500 3 0 0 0 out
wait 1000
cue 3500 Detail
locator 1000 on
locator 4500 off
```

**Watch** Open the pin menu to visit Detail. The inset shows how much of the original scene is visible.

## Generating motion

### Set a tempo

Let gives a number a name. Define it before using it. Keep arithmetic together without spaces. The hash sign starts a comment.

**Build** Define a variable and use it in a calculation to time a movement.

```text
frame 1
let beat 600
# Rise, pause, return
object 2
after beat*2 1 0 0 -0.2
wait beat
after (beat+beat) 1 0 0 0
```

**Watch** A single change to beat adjusts all five beats. Try 800 milliseconds for a four-second sequence.

### Trace a path with math

Repeat generates keys before playback. The counter i starts at zero. End closes the block. Sine and cosine take degrees and can place the object along an ellipse.

**Build** Use a repeat block with trigonometry to produce multiple positions.

```text
frame 1
let steps 8
object 2
repeat steps
  let a (i+1)*360/steps
  let x (cos(a)-1)*0.12
  let y sin(a)*0.18
  after 4800/steps 1 0 x y linear
end
```

**Watch** Try 16 steps. The path becomes smoother and the duration stays at 4.8 seconds. Use a step count that gives whole milliseconds.

### Reverse on each pass

Loop controls playback of the entire scene. Repeat restarts from the first pose. Pingpong alternates directions. Once stops after one pass.

**Build** Make an object travel out and back with pingpong playback.

```text
frame 1
loop pingpong
object 2
after 2400 1 0 0.2 0 smooth
```

**Watch** Compare loop repeat with loop pingpong. A repeat block creates keys. A playback loop reuses the keys you already have.

## Camera effects and linked scenes

### Skew a close-up

Shear skews the camera horizontally after rotation. Its value is horizontal displacement per vertical unit. Zero is upright. Use values from minus two to two.

**Build** Skew the camera during a close-up and return to an upright view.

```text
frame 1
camera
after 2400 1.8 12 0 0 smooth shear 0.4
wait 600
after 1800 1 0 0 0
```

**Watch** Reverse the sign of shear. The scene leans the other way even when the camera turns in the same direction.

### Travel through a nested scene

Dive repeats a view inside itself. Start centered at 1× with no turn. End at 2× or more inside the frame with a whole number of turns. Both endpoints need zero shear.

**Build** Create an infinite zoom using dive or out.

```text
frame 1
loop dive
camera
at 0 1 0 0 0
at 2500 2 18 0.08 -0.04 linear
at 5000 4 0 0.1 0 linear
```

**Watch** Try loop out for the reverse journey. The time slider moves toward zero.

### Direct a two-scene film

Create another frame and draw its contents. Next tells the presentation where to go after one pass. Each frame has its own objects and IDs.

**Build** Animate an object and the camera, add a cue and link your first frame to your second.

```text
frame 1
loop once
cue 0 Begin
object 2
after 4000 1 0 0 -0.2 linear
camera
after 4000 1.5 0 0 0
cue 3500 Horizon
next 6
```

**Watch** Let the scene finish or use the linked scene arrow. The second frame holds the artwork you drew. To extend your film, keep it on the board and add a script to the second frame through Camera moves.
