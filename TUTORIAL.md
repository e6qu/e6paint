# Learn animation on the canvas

[Start lesson 1 in your browser](https://e6qu.github.io/e6paint/#demo/lesson/1)

| Section | Lessons | First exercise |
| --- | --- | --- |
| [First moves](#first-moves) | 1–3 | [Zoom toward the sun](https://e6qu.github.io/e6paint/#demo/lesson/1) |
| [Timing and layers](#timing-and-layers) | 4–8 | [Move the sun](https://e6qu.github.io/e6paint/#demo/lesson/4) |
| [Events and narration](#events-and-narration) | 9–11 | [Reveal a title](https://e6qu.github.io/e6paint/#demo/lesson/9) |
| [Generating motion](#generating-motion) | 12–14 | [Set a tempo](https://e6qu.github.io/e6paint/#demo/lesson/12) |
| [Camera effects and linked scenes](#camera-effects-and-linked-scenes) | 15–17 | [Skew a close-up](https://e6qu.github.io/e6paint/#demo/lesson/15) |

Open the book beside Templates in the top strip. On a phone, open Templates and tap the book in its header. You can also start from Scenes or the animation editor. Each lesson runs on a private practice canvas. Your board and any open animation draft stay in place.

Start with the first lesson or pick a section from the lesson menu. Watch the example, drag the time slider, then try the edit under the title. Run checks the resulting timeline against the exercise and plays your version. Other valid animations play too. Use the lightbulb to load the answer or the reset arrow to restore the example. Both replace the current practice draft. The arrows switch lessons. Escape returns to the board. Drafts and progress last until you reload or close the app. With reduced motion on, drag the slider to inspect each pose.

On desktop, click a diamond below the slider to jump to a key or event. The track readout shows the current pose. Press Space to pause or continue, use the left and right arrows to change lessons and press Ctrl/Cmd + Enter to run a draft. While editing text, the arrow keys and Space stay with the editor. Expand Language reference for a quick lookup. Share a lesson by copying its URL outside a room. Recipients start with the published example.

The first scene is frame 1. Its sun is 2, its moon is 3, its title is 4 and its clock is 5. Frame 6 holds the second scene. These numbers belong to the practice canvas. On your own board, choose a frame, open Camera moves and select Code. Use Element IDs to find the numbers to substitute. See the [language reference](ANIMATION.md#reference) for all arguments and limits.

## First moves

### Zoom toward the sun

Each line gives one instruction. The frame is our stage. The camera controls what you see. Read each at line as time, zoom, turn, X, Y. Time is in milliseconds. Over 3 seconds the camera goes from the whole stage (1×) to a closer view (1.5×).

```text
frame 1
camera
at 0 1 0 0 0
at 3000 1.5 0 0 0
```

**Try it** Zoom to 2× in the same three seconds. Edit the number just after 3000 on the last line.

**Answer** Replace `1.5` with `2`.

### Aim the camera

A keyframe describes the view you want to reach. The last two numbers move its center in fractions of the frame. Positive X looks right. Positive Y looks down. The little moon sits a quarter of the width to the right of center.

```text
frame 1
camera
at 0 1 0 0 0
at 2600 2 0 0.25 -0.15
```

**Try it** Look equally far left. Change the final X offset to negative one quarter and keep the height.

**Answer** Replace `0.25` with `-0.25`.

### Turn the view

The third value after at is the angle in degrees. Positive turns clockwise. A key gives the total turn from the original view. The camera zooms in while it turns. Scrub halfway to see both changes at once.

```text
frame 1
camera
at 0 1 0 0 0
at 4000 2 30 0 0
```

**Try it** Turn counterclockwise by 45 degrees while keeping the same zoom.

**Answer** Replace `2 30` with `2 -45`.

## Timing and layers

### Move the sun

The object instruction starts a track for a board element. The sun begins small and low. Its scale is relative to its original size. The final pose restores its size and position. Only the sun moves.

```text
frame 1
object 2
at 0 0.5 0 0 0.35
at 3000 1 0 0 0
```

**Try it** Keep the start. End one fifth of the frame height above the original position.

**Answer** Replace `3000 1 0 0 0` with `3000 1 0 0 -0.2`.

### Hold a beat

Use at for a time from the beginning. Use after for a delay from the previous key on this track. A wait holds the last pose. The sun rises for 1 second, stays still for 1 second and returns over 1.5 seconds.

```text
frame 1
object 2
at 0 1 0 0 0
after 1000 1 0 0 -0.2
wait 1000
after 1500 1 0 0 0
```

**Try it** Double the pause. The return should now finish at 4.5 seconds.

**Answer** Replace `wait 1000` with `wait 2000`.

### Shape the speed

The word at the end of a key controls the approach to it. Linear keeps progress steady. In accelerates, out brakes and smooth does both. Hold keeps the earlier pose until the key, then cuts. The default is smooth.

```text
frame 1
object 3
at 0 1 0 -0.5 0
after 1500 1 0 0 0 linear
after 1500 1 0 -0.5 0 in
after 1500 1 0 0 0 out
after 1500 1 0 -0.5 0 hold
```

**Try it** Replace the final jump with a smooth trip back to the left.

**Answer** Replace `hold` with `smooth`.

### Run tracks together

Every track starts at scene time zero. Moving to a new track resets its own clock. Here the camera keeps moving after the moon stops. A finished track holds its last pose.

```text
frame 1
camera
after 4000 1.4 0 0 0
object 3
after 2000 1 0 -0.5 0 linear
```

**Try it** Make the moon and camera finish at the same time. Keep the four-second zoom.

**Answer** Replace `2000` with `4000`.

### Choose a pivot

A group shares one track. Its first object is the pivot. Watch the moon circle the sun. An object can only be on one motion track per script. Changing the angle moves every member around the pivot.

```text
frame 1
group 2 3
at 0 1 0 0 0
after 5000 1 360 0 0 linear
```

**Try it** Reverse the orbit without swapping the objects. Make one full counterclockwise turn.

**Answer** Replace `360` with `-360`.

## Events and narration

### Reveal a title

Events use time from the start of the scene, even after a wait. Hide and show control visibility. Text changes a label. Color takes six hex digits for RGB or eight for alpha followed by RGB. Events at one time run in written order.

```text
frame 1
hide 4 0
text 4 1500 High tide
color 2 1500 FF8870
show 4 1500
cue 3500 Finish
```

**Try it** Make the sun turquoise at the reveal. Use the hex color 52E4D1. Scrub back to see the original gold.

**Answer** Replace `FF8870` with `52E4D1`.

### Count down

Timer targets a label. Give the start and end in milliseconds, then the two clock readings in whole seconds. A caption stays on screen as the view changes. A caption with no words clears it.

```text
frame 1
caption 0 Watch the clock
timer 5 0 3000 -3 0
caption 3000 Dawn
caption 4500
```

**Try it** Count up from zero to three instead. Keep the same duration.

**Answer** Replace `-3 0` with `0 3`.

### Guide the audience

A cue names a moment you can jump to. A locator shows the whole frame with the current view outlined. Use it during a close-up. The camera holds still for the final second so you can inspect the moon.

```text
frame 1
cue 0 Wide
camera
wait 1000
after 2500 3 0 0.25 -0.15 out
wait 1000
cue 3500 Moon
locator 1000 on
locator 4500 off
```

**Try it** Show the overview immediately, before the zoom begins. Jump to the Wide cue to check.

**Answer** Replace `locator 1000` with `locator 0`.

## Generating motion

### Set a tempo

Let gives a number a name. Reuse it in a calculation to keep the parts in sync. Use parentheses and the four arithmetic operators with no spaces inside a calculation. The hash sign starts a comment.

```text
frame 1
let beat 600
# Rise, pause, return
object 2
after beat*2 1 0 0 -0.2
wait beat
after (beat+beat) 1 0 0 0
```

**Try it** Set one beat to 800 milliseconds. The five beats should take four seconds in total.

**Answer** Replace `600` with `800`.

### Draw an orbit with math

Repeat generates keys before playback. The counter i starts at zero. End closes the block. Sine and cosine take degrees. Here they place the moon along an ellipse. More samples make the path smoother. The time per step shrinks as the count grows.

```text
frame 1
let steps 8
object 3
at 0 1 0 0 0
repeat steps
  let a (i+1)*360/steps
  let x (cos(a)-1)*0.25
  let y sin(a)*0.3
  after 4800/steps 1 0 x y linear
end
```

**Try it** Double the sample count to 16. The orbit should still last 4.8 seconds.

**Answer** Replace `steps 8` with `steps 16`.

### Reverse on each pass

Loop controls playback of the entire scene. Repeat restarts from the first pose. Pingpong alternates forward and backward. Once stops after one pass. This is separate from using a repeat block to generate keys.

```text
frame 1
loop repeat
object 3
at 0 1 0 -0.5 0
after 2400 1 0 0 0 smooth
```

**Try it** Have the moon glide back instead of jumping to the left after each pass.

**Answer** Replace `loop repeat` with `loop pingpong`.

## Camera effects and linked scenes

### Skew a close-up

Shear skews the camera horizontally after rotation. Its value is horizontal displacement per vertical unit. Zero is upright. Use values from minus two to two. The camera alone supports shear.

```text
frame 1
camera
at 0 1 0 0 0
after 2400 1.8 12 0 0 smooth shear 0.4
wait 600
after 1800 1 0 0 0
```

**Try it** Lean the view the other way with the same strength. Keep the clockwise turn.

**Answer** Replace `shear 0.4` with `shear -0.4`.

### Travel through a nested scene

Dive repeats a view inside itself. Start centered at 1× with no turn. End at 2× or more, inside the frame, with a whole number of turns. Both endpoints need zero shear. Out plays the same path in reverse.

```text
frame 1
loop dive
camera
at 0 1 0 0 0
at 2500 2 18 0.08 -0.04 linear
at 5000 4 0 0.1 0 linear
```

**Try it** Reverse the journey. Watch the time slider move toward zero as the view pulls back.

**Answer** Replace `loop dive` with `loop out`.

### Direct a two-scene film

Combine an orbit, camera push, title change and cue. Once allows the scene to hand off to another frame with next. The second frame has its own entrance animation. On your board, save a script on a frame to run on arrival or on a shape to run on click while presenting.

```text
frame 1
loop once
cue 0 Begin
group 2 3
after 4000 1 360 0 0 linear
camera
after 4000 1.5 0 0 0
text 4 2000 First light
cue 3500 Horizon
# next 6
```

**Try it** Remove the comment marker from the last line to link to frame 6. Run to watch the handoff. With reduced motion, choose the linked scene manually.

**Answer** Replace `# next 6` with `next 6`.
