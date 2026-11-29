# ADR 0051: The blur follows the glass it is behind, frame by frame

- Status: proposed
- Date: 2026-11-29
- Lot: D-42

## Context

ADR 0027 gives the compositor the blur region of each glass surface, in the surface's
coordinates, at its commit. The author found on his laptop that the blur does not take part in
the animations: a panel of the bar, the launcher, the Apps view, a menu of the dock fade in from
a smaller size, but the blur behind them shows whole, at its final size and full opacity, from
the first frame, and stays to the last; a menu closed by a click elsewhere, or a glass window
that closes, loses its blur at once while its last image shrinks and fades.

Two kinds of animation are concerned:

- **Drawn by the compositor**: windows opening and closing, the closing of the shell's menus,
  Mission Control, Super + P, the on-screen display. The compositor knows every frame.
- **Drawn by the client**: iced draws the panels of the bar, the launcher, the Apps view, the
  menus of the dock, the notification bubbles, faded, moved and scaled inside their surface
  (`animated::Reveal`), without changing their layout. The compositor sees one surface whose
  pixels change; the region the glass declares comes from the layout, so it never moves.

`ext_background_effect_v1` carries a region, not an opacity. A glass that fades draws its tint
at a fraction of its opacity; the blur behind it must fade the same way, or a blurred rectangle
with a sharp edge shows before the glass does.

## Decision

**The compositor composes the blur with the surface it is behind.** Its blur gets the same
place, the same scale, the same corners and the same opacity as the surface, in every
animation it draws: the open window, the closing of a window or of a shell menu (their last
image keeps the region and opacity of their glass, shrunk and faded with it), Mission Control.
No blur is drawn at opacity 0, and none outlives its surface or its last image.

**The client declares its glass where it is drawn, at each frame.** In sherlock-ui, each
`animated::Reveal` lays its motion (scale, offset, cut, opacity) on a stack while its content is
operated on; a glass under it declares its region moved, scaled and cut accordingly. iced_exwlshell
already gathers the regions at each redraw and stages them before the frame's commit: the region
follows the glass frame by frame without anything else.

**The opacity goes with a private protocol, `sherlock_glass_v1`.** One object per surface,
`set_opacity`, double-buffered like the region: both apply at the same commit as the frame. The
compositor multiplies it with the opacity it gives the surface itself. Any client may bind it;
it is offered on both sockets. sherlock-ui binds it on the surfaces' own connection, on a queue
of its own that is never read from directly (no blocking round trip in a frame), through a sink
the patched iced_exwlshell calls at each redraw of a surface with glass (`SHERLOCKOS.md`). Until
the manager is bound (the first frame of a program, or a compositor without the protocol), a glass
that is not whole declares no blur rather than a whole one.

## Consequences

- Every glass of the shell follows its animations without a change in the programs, but for
  the notification bubbles, which iced's `float` moves (`Reveal::drawn_at`).
- While a glass moves or grows, its blur is computed again at each frame, as ADR 0027 already
  does when what is behind it moves. At rest nothing changes.
- One surface has one blur opacity: the glasses of one surface that fade differently (two pages
  crossing) are laid over one another as translucent layers are.
- The patch of iced_exwlshell grows by one change that only SherlockOS needs.
- The region stays made of rectangles: the corners are steps of a pixel, as before.

## What would change the decision

- An opacity, or a whole effect description, in `ext_background_effect_v1` or another common
  protocol: `sherlock_glass_v1` would give way to it.
- The shell's animations moving to the compositor (a protocol to animate a surface), which would
  then know the motion without the client declaring it.
- Measurements on the reference machine showing the blur computed at each frame of an animation
  costs more than a millisecond per frame.
