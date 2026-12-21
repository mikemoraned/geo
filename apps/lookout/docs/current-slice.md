# Current Slice: Simple notifications in the App

### Target

Whilst we still have a precision hovering around 0.6 or 0.7 we probably don't want to be doing very pro-active notifications e.g. like a pop-up or similar. However, we do probably want to have something which more strongly indicates something is coming-up.

So, we should have something that is tied to when a crossing becomes predicted and/or changes prediction

### Straw Man

The picture in my head is something like an 80's style side-scrolling game e.g.
* transition from predicted:
  * -> to actual crossing: an "explosion" where the circle quick grows from current size to fill the frame, and fades to zero opacity before totally disappearing
  * -> to failed crossing: same, but is colored with a red tinge
* transition to -> predicted: an "inverse explosion" effect which is basically the opposite of "transition from predicted -> to actual crossing"

I'm not totally set on whether the View layer in Crux should calculate the transitions or if we switch to use something like D3 which can handle applying animations like this natively, as a hook on top of the insert/update/deleted state diffs. If we choose to use D3, we could perhaps switch the current display to use this.

It may also be worth considering switching display to use SVG rather than Canvas as this will probably make applying animations easier.

