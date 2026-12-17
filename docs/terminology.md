# e6paint terminology

Use this guide to match the names you see in the [editor](../UX.md) to
the [API](../API.md) and [animation language](../ANIMATION.md).

## Drawing

| Term | Meaning |
| --- | --- |
| Board | The document containing your drawings, diagrams, presentations and scripts. One board can contain several presentations. |
| Canvas | The infinite drawing surface. Pan to move across it and zoom to change the scale. |
| Viewport | The part of the canvas you can see. A viewport screenshot excludes editor controls. |
| Object or element | One item on the board, such as a sticky note, shape, line, image or frame. The API calls it an element. |
| Selection | The objects your next editing command affects. A group lets you move several objects as a unit. |
| Layer | An object's entry in the layers list. Stacking order controls which objects paint over others. |
| Label | Text attached to an object. A text box is a separate object. A comment is an annotation for collaborators. |
| Auto fit | A sticky note setting that adjusts text size to fit the note as you type. |
| Connector and anchor | A connector joins objects. An anchor attaches an endpoint so it follows an object when it moves. An arrowhead is an endpoint style. |
| Template and scheme | A template inserts editable objects. A scheme sets the colors used when inserting them. |
| mol | The diagram language. Expand its source to create editable objects and connections. [Diagram code](../UX.md#diagrams-and-templates) |

## Presenting and animating

| Term | Meaning |
| --- | --- |
| Frame | A rectangular area of the board that defines a shot. A frame can contain other frames. |
| Slide | A frame viewed as a stop in a presentation. |
| Presentation or deck | An ordered set of slides. Its path is the order you visit them. Moving a slide on the board and reordering the path are separate operations. The API uses `deck`. |
| Scene | A part of the board you can stage and animate. Use **Scenes** to find frames, triggers and scripts across presentations. |
| Camera | The view of a scene. A camera move can pan, zoom, rotate or shear the view without moving the artwork. |
| Transition | The motion used to enter a slide. A transition can be a single move or a longer sequence. |
| Trigger and action | A trigger starts an action. Entering a slide or clicking a presentation button can start a camera move or script. |
| Script | Instructions that animate the camera or objects, change what appears or link scenes. [Language reference](../ANIMATION.md#reference) |
| Fragment shader | A [formula](../ANIMATION.md#fragment-shaders) that paints each pixel of a rectangle or ellipse during playback. Its inputs include location, elapsed time and the shape’s color. |
| Track | The sequence of changes for a target, such as the camera or a shape. Several tracks can run together. |
| Pose and keyframe | A pose describes the target's transform. A keyframe sets a pose at a specific time. Easing controls how the target moves between poses. |
| Playhead | The current time on the timeline. Scrub by dragging it to inspect a moment. |
| Cue and caption | A cue names a moment. A caption puts text on screen for the audience. |
| Loop and link | A loop repeats playback. A link in a script continues into another scene. |

## Names and numbers

A sticky can display **First draft**, have the script reference `@idea` and
have numeric ID `1` on a new board. Editing the label changes what people
read. Renaming the reference changes how you address the sticky.

- Use `idea` as a name and `@idea` to refer to it. Names are case-sensitive.
  Start with an ASCII letter and use up to 48 letters, digits or underscores.
- An ID is a document-specific identifier. Use the ID returned by the host
  where a [command needs a number](../API.md#address-elements-by-name).
- In `after ms=2000 y=-0.2`, `ms` sets the duration and `y` sets vertical travel.
  The preceding `object id=@idea` selects the target.
  A variable holds a value you can reuse in an expression.

## Sharing and automation

| Term | Meaning |
| --- | --- |
| Local board | A board saved by the browser or desktop app on your device. A demo board is temporary. |
| Room and relay | A room is a shared board. The relay stores its data and distributes updates. Room links carry permission to view or edit. |
| Projection | A second view for an audience. The presenter controls the board. [Project to a display](../UX.md#project-to-a-tv-or-second-display) |
| Host | The process or tab that owns a live board. A headless host runs without a window. |
| API and command | The board's programming interface and one request to it. An operation such as `create` specifies what to do. |
| CLI | The command-line interface of `e6-app`. Run a subcommand such as `read` to control a host. [CLI example](../README.md#cli) |
| MCP | Model Context Protocol. Clients call named tools such as `board_read` or submit a command to `board_command`. [Connect a client](../MCP.md) |
| stdio and Streamable HTTP | Two ways to carry MCP messages. A client starts a process for stdio. HTTP clients connect to an existing listener at `/mcp`. |
| Bridge | A local host that forwards commands to a browser tab you explicitly attach. [Attach a tab](../API.md#connect-a-local-web-board) |

[Quickstart](quickstart.md) · [All guides](../README.md)
