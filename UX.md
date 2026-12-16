# Board journeys and design review

The primary user is a workshop facilitator who collects ideas, maps decisions
and presents them without leaving the board. The test case is a sprint
retrospective with three frames, twelve notes and a release decision diagram.

## From the first gesture to the next task

Keep the object and the pointer together. The violet handles mark actions on the selection.
A small readout follows a drag and explains connection handles on hover. It accepts no input.
The top strip stays in place and the canvas keeps focus.

| Journey | Friction observed | Check |
| --- | --- | --- |
| Sketch and refine | Fast moves, handle drags and drops disappeared between paints. | Draw backwards, move, resize and drag the violet dot onto a second node. Check both anchors without visiting a menu. |
| Capture a thought | Placing a note interrupted layout by opening the editor. | Place a blank 180 × 180 note or drag to size it. Move it before writing. Double-click or press Enter to edit, then press Enter to commit. |
| Leave a repeated tool | Escape still left the next drawing tool in repeat mode. | Escape, choose Select or tap the active rail tool. The next single placement selects its result. Exit a presentation with the editing camera restored and no armed drawing tool. |
| Edit on a narrow board | The selected note could run beyond the edge. The text icon disappeared once it had content. | At 390 pixels wide, enter a note near the lower right. Pan once on entry to expose it, retain zoom and world coordinates, and keep the text icon available for another edit. |
| Recover a hidden style | Turning off both fill and border left a blank result. | Use Drawing style to restore the previous outline or pick a visible fill. No invisible item is added to history. |

## Journey review

| Journey | Friction observed | Design and verification |
| --- | --- | --- |
| Align labels | Alignment was hidden behind the size control and absent on connectors. | Use the three alignment icons on a wide screen or the type menu on a small screen. Keep multiline connector text anchored to the route. Verify glyph positions, saved alignment and SVG anchors. |
| Adjust stroke weight | The initial width was between presets. | Start on the third of six previews, remember the last choice and allow precise numeric widths. |
| Switch lighting or start fresh | Local appearance and document content have separate lifetimes. | Keep the moon or sun at the top right. Confirm before clearing local content and preferences. Hide the trash action in shared rooms. |
| Review visually with an agent | Reading object data hides the effect of zoom and overlays. | Capture the live editor, identify a note by pixel, edit its label and inspect the clean view. |
| Place a shape or a note | The palette covered the drop area and suggested an extra step. | Select the tool and click the board. The top strip exposes optional choices. Drag directly from either toolbar to place at the drop point. Drag on the canvas to size a shape, even in a single fast motion. |
| Draw a diagram repeatedly | Arrows were hidden in a second menu. | Pick Arrow and pin it. Reload, draw from the rail and unpin. The branching icon in the header opens the diagram gallery. |
| Navigate with a tool active | Opening any panel hid the minimap while its toggle stayed lit. | Keep the map visible next to panels. Check zoom, drag, jump, fit and close with Shapes armed and verify the object count. |
| Read notes from across the board | The original 126-unit notes used 17-unit text even for a two-word answer. Zooming in to read one note hid neighboring answers. | Auto fit measures words against both dimensions. Short answers grow, explicit line breaks survive and long tokens wrap by grapheme. Test short and long text and resize the note. |
| Write, emphasize and keep typing | The selection strip disappeared on entry. The editor broke lines differently from the final note. | Keep formatting visible, show the measured size and support Ctrl/Cmd+B, I and U. Enter commits a label. Shift+Enter inserts a break. Check that the selected note keeps focus when formatting ends. |
| Resize a diagram or a set of notes | Text kept its old size, and a tilted member disabled group handles. | Show dimensions and type size while dragging. Scale each label from its original size. Tilted groups scale proportionally. Undo once to restore the whole selection. Keep the toolbar on objects that remain visible after Undo and Redo. |
| Draw a series in the same style | A new shape lost the last stroke, fill and text settings. | Reuse explicit formatting across new objects. Keep fills for notes, shapes, comments and frames separate. Reload and create another object, then use Reset drawing defaults from the board menu. |
| Make a collection consistent | Only one item exposed formatting. Replacing a complete diagram style would overwrite unrelated settings. | Show shared controls for mixed objects. Use the first non-sticky label for mixed typography so Auto fit stays specific to notes. Test two notes with different fonts and one shared change. |
| Turn decisions into diagrams | A two-box example gave no starting point for a branch, a team or a topic map. A perpendicular elbow could run along the target border. | Template previews show each topology. Each starter creates a named frame, separate editable nodes and bound edges in one undo step. Move a node, follow the arrow, then present the frame. |
| Distinguish relationships | Color alone could not convey categories. Preset widths left large jumps between strokes. | Mix translucent fills, hatch density and four stroke patterns. Preview patterns on the toolbar and verify exported opacity. |
| Present out of order | A question about another topic required a detour through overview. Playback was fixed at five seconds. | Click the counter for named frames, use Page Up or Page Down to resume, and set timing and looping from the clock. Escape restores the working camera. |

The sticky interactions draw on [Miro’s sticky note guide](https://help.miro.com/hc/en-us/articles/360017572054-Sticky-notes).
The interval and loop controls draw on [Prezi’s autoplay guide](https://support.prezi.com/hc/es/articles/360003479154-Reproducci%C3%B3n-autom%C3%A1tica-para-presentaciones-descargadas).
The defaults and keyboard choices are specific to e6paint.

## From the gallery to a live presentation

| Journey | Interaction | Check |
| --- | --- | --- |
| Try a layout | Open `?demo=1`, switch schemes and select a tile | The temporary board starts empty and leaving it preserves the local document. |
| Facilitate a sprint | Insert a board, move cards and edit labels | The whole template inserts in one undo step. Cards remain separate objects. |
| Explain a process | Start with a workflow or BPMN approval | Moving a connected shape keeps the sequence flow attached. BPMN is a visual example without execution semantics. |
| Run two talks | Insert two presentations, exit and switch with Presentations | Each counter and topic map follows its own path. |
| Answer a question | Click a subtopic and use ↑ to return | The nearest containing frame provides the way back. Escape returns to the editing view. |
| Choreograph a transition | Edit a button from Arrange, then test it | Changing the camera leaves board geometry intact. Reduce motion jumps to the final pose. |
| Explore a repeating artwork | Play Infinite garden and pause during a dive | A repeated projection allows continued magnification with bounded coordinates. |

The spatial path draws on [Prezi's overview and topics](https://prezi.com/page/rzvqj4oi2nn7/mastering-prezi-present)
and [nested frames](https://prezi.com/page/cU9wgNz6BBZsZSdfJAGq4z/build-a-zoomable-timeline-in-prezi).
Preview images from [Vaskange](https://www.youtube.com/watch?v=Jyo1nsKVngg)
and [Zoomquilt](https://www.youtube.com/watch?v=RpHnKaxt_OQ) informed the
zoom experiment. All garden shapes are generated locally.

## Authoring and sharing a camera path

[Prezi's overview and topics](https://prezi.com/page/rzvqj4oi2nn7/mastering-prezi-present)
informed the split between an overview and a focused destination.
[Keynote's action controls](https://support.apple.com/guide/keynote/animate-objects-on-a-slide-tanf96d92cb6/mac)
informed the ordered moves, timing and preview. The editor follows
[W3C guidance on dragging alternatives](https://www.w3.org/WAI/WCAG22/Understanding/dragging-movements)
with click-to-center, typed values and single-click ordering controls.

| Journey | Friction found | Design and verification |
| --- | --- | --- |
| Direct a slide | An action hidden in Arrange required a separate button. | Select a frame and open Camera moves. A nested slide always targets itself. |
| Refine a close-up | Two moves to the same slide looked alike. | Show zoom, angle and time in each row. Duplicate, adjust the viewfinder, then reorder without dragging. |
| Rehearse safely | Saving before testing made experiments change the board. | Play the draft in the real renderer. Escape returns to the same move. Save once or cancel. |
| Edit on a phone | A wide two-pane dialog pushed actions out of reach. | Stack the moves and preview, scroll the body and keep the footer accessible. |
| Hand off a detail | A slide number alone lost the presentation and framing. | Link the template, palette and relative camera pose. Check the URL in a fresh tab and verify a viewer link after room sync. |

## From a quick transition to a cutscene

The selection toolbar stays compact. A presenter can set a transition in
Camera moves without opening the timeline. For animation, the stage and
property controls sit above the tracks. The same row controls work by touch
or numeric entry on narrow screens. The timeline borrows the playhead and
property key workflow from [Adobe Animate](https://helpx.adobe.com/animate/desktop/animation/creating_a_motion_tween_animation.html).
Repeat and ping-pong follow [Web Animations playback directions](https://developer.mozilla.org/en-US/docs/Web/API/KeyframeEffect/KeyframeEffect).

| Journey | Check |
| --- | --- |
| Describe progress | Insert a Kanban board and move an individual card. Color headers and count badges distinguish lanes. Move a card across the header boundary to update both counts. Editing the count directly makes it a manual label. |
| Time an entrance | Select the sun track in Cutscene, scrub to the arrival key and drag the sun. Other tracks keep their timing. |
| Program a variation | Enter a repeat block in Code. Inspect the timeline and return to the original source. Only explicit expansion replaces the program. |
| Hand off between scenes | Pause Linked animation on its second slide. Open the link in a fresh tab and verify the playhead. |
| Resume a meeting | Escape restores the board view, including ordinary selection, drawing and presentation tools. |

## Learning animation

The book beside Templates, the scene panel and the timeline open the same
practice canvas. Keeping the scene visible while the instructions scroll
lets a phone user compare edits with the result.

| Journey | Check |
| --- | --- |
| Build a scene | Open the book. Verify there is no artwork or playback. Create a frame, drag out a shape, select it by ID and move it. |
| First movement | Open the empty editor. Type the frame and object instructions on separate lines. Enter a movement using a different duration, run it and scrub the object track. |
| Expand the scene | Visit the group, label and linked-scene lessons. Create each missing element and verify that the guide uses its ID. |
| Keep the result | Preview, keep on board, verify the script refers to the copied artwork and undo the insertion in one step. |
| Change a working script | Try the numbered example. Check that the unmodified example plays and leaves the goal open. Follow the syntax to change the highlighted line or insert new lines. Run again and check completion. |
| Correct a mistake | Enter a zero scale. Check the line number, fix the value, run again and keep the result when changing lessons. |
| Return to an existing project | Start from an open animation draft, rehearse a lesson and press Escape. Verify the draft, board elements and working camera survive. |
| Learn without autoplay | Enable reduced motion. Seek to a cue, use the linked scene arrow and replay at the initial pose. |
| Share an exercise | Open the lesson URL in a fresh browser. Verify that it asks you to build the scene from scratch. |

## Authoring a presentation

| Journey | Friction observed | Check |
| --- | --- | --- |
| Start from an empty board | The presentation picker only appeared after a deck existed. | Open the screen icon, create a deck and rename it. Check that the first slide keeps its own title. |
| Compose a path | A list alone hid the relationship between nearby and nested slides. | Add a sibling and an inset, drag a slide on the map, undo, then change playback order. |
| Animate a layer | Creating a track required finding the same object twice. | Select a layer and add its entry track. Verify its existing click script still works. |
| Rehearse a loop | Only special templates had a zoom portal. | Turn on ∞, advance through the final slide and return with Escape. Check the original board view and panel. |
| Share a viewpoint | A skewed image needs matching hit areas. | Click a button after shear and rotation. Reopen the link and check the same projection. |

## Managing a page of scenes

| Journey | Friction observed | Check |
| --- | --- | --- |
| Find a cue | The presentation picker listed only deck starts. | Open Scenes and filter the entire page without entering a presentation. Find two Surface buttons by their source scenes. |
| Rehearse a change | Testing an action required locating a shape and opening its menu. | Play the row directly, exit and open its editor. Rehearsal leaves the stored action unchanged. |
| Diagnose a missing target | A hidden destination only surfaced during playback. | Hide a linked frame, filter by the issue count, then undo and check that playback is available. |
| Choose a starting point | An author had to wire even a simple branching story from scratch. | Open the template grid from Scenes. Insert Ocean explorer and test both return paths. |

## Finding and reusing work

| Journey | Friction observed | Check |
| --- | --- | --- |
| Find a decision | Typing after Cmd/Ctrl + F replaced the selected frame title. The search field moved as the result list shrank. | Pin the field at the top. Cycle through visible results with Enter and Shift + Enter. Keep the selection clear of the panel and close with Escape. |
| Pick a starting point | Categories and palette names wrapped together on a phone. | Use a compact category picker and four miniature palettes. Search for “daily scrum” and use Enter to insert or Shift + Enter to present. |
| Reuse an animated slide | Duplicating the frame left the artwork and track targets behind. | Duplicate Cutscene, play the copy and undo once. Check that the source is unchanged. |
| Answer a question mid-scene | Panning dropped the animation and snapped objects back to their original positions. | Freeze the current poses, explore a detail, reopen the link in a fresh tab, then press Space to continue. |
| Show the artwork | Controls covered some of the image. | Use H or the playback menu to hide them. Tap empty space to restore them. |

## Layout

The horizontal toolbar stays below the header as the selection changes.
Icons show their names on hover. The font control displays the measured size
with a violet tint when Auto fit is on. The plus and minus controls switch
to manual sizing. On small screens emphasis moves into the font menu.
The left rail scrolls if the pinned tools exceed the available height.

```text
[board title] [Diagrams]                       [Present] [Share]
[tools]      [fill] [T] [− 25 +] [B I U S] [copy] […]
             ┌───────────────┐
             │    Release    │ ──────────▶  ◇ Ready?
             │     plan      │
             └───────────────┘                    [map] [zoom]
```

Ink #23253A, violet #5346D7, selection tint #ECEAFF and paper #FFFFFF
keep the interface quiet beside lemon #F7E97B and mint #AEEED6 notes.
Ubuntu Light carries headings and everyday labels. Hack gives technical
labels fixed-width characters. Keep motion in the camera and respect the
existing reduced motion setting.

## Boundaries

Text formatting applies to the whole label. Partial-word rich text would
need a separate document representation for styled spans. Manually sized labels scale on resize and only reflow on typing. Auto fit also adjusts the size as you type. The diagram
starters are freely editable graphs. They do not automatically rearrange
siblings when a node is added. The autoplay interval belongs to the current session. Authored move durations
travel with the document. Presenter-only speaker notes remain an open journey.

## Project a workshop

| Journey | Interaction to check |
| --- | --- |
| Present on a TV | Choose the cast icon next to Overview. Select a display, then jump between two animation cues. Check the picture and caption on the receiver while the timeline stays on the laptop. Leaving playback must end this session before the editor appears. |
| Draw for a room | Open the audience window from Share. Move it onto the second display, press F and draw on the board. Open a menu, then pan the camera. The board moves on both displays and menus stay private. Close the window and check that the cast icon resets. |
| Recover from a blocked connection | Deny pop-ups or cancel the device chooser. Check for an explanation and another chance to choose a destination. Escape dismisses the picker and keeps the slide open. |

## Preview, direct and share a film

| Journey | Interaction to check |
| --- | --- |
| Explore a deck | Move across a gallery cover. Inspect different scenes without inserting a board or starting playback. Repeat with reduced motion and a stationary cover. |
| Study the launch | Start Falcon 9 launch, open the cue list and jump to Merlin bells. Scrub across ignition and return to an earlier cue. The rocket stays vertical until clear of the tower. Compare the shock diamonds with the expanding vacuum plume and check that captions stay readable during both camera moves. |
| Keep a close-up in context | Jump to Engine layout. Check that the inset outlines the engine diagram and returns to a wide view after Center bell. Pause on Contact in Rendezvous and step to Hard capture. Both times should survive a paused-link reload. |
| Direct a group | Add an object lane, choose Actions and Move together, then rotate the group. Seek backward through a visibility or label change and verify that leaving playback restores the board. |
| Review remotely | Pause the flight on a close-up and reload the URL. Compare its camera and cue with the API's paused state. The original source stays editable in Code. |
