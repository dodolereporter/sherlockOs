# Sherlock's companion

Lot A-24d. The second of Sherlock's three presences (lot A-24, decision 4 of J4): beside the
mascot of his panel and his head in the bar, a small Sherlock in a round bubble on the screen,
which shows what he does, can be moved, and can be hidden. Program: `sherlockos-companion`
(crate `desktop/companion`), started with the session.

## What it shows

The mascot (`sherlock_3d::Sherlock3d`, in 3D on the GPU, its still picture in software) in a
bubble of `presence::COMPANION` (112), the glass and the border of the panels, near the lower
right corner of the screen, above the windows (layer `top`), never taking the keyboard. His
mood follows Sherlock's single state (`sherlock-state`, see `docs/sherlockd.md`), as the panel
(lot A-24e) and the head do, by the same mapping (`Mood::from(State)` in `sherlock-3d`):

| State | Mood |
| --- | --- |
| `rest`, `listening` | at rest, blinking now and then |
| `thinking` | thinks |
| `waiting-consent`, `alert` | curious and a bit worried (`Peek`) |
| `success` | happy, then rests |
| `failure` | sorry, then rests |

His eyes and head follow the pointer (lot M-01). Under « Réduire les animations » nothing
moves: the frame shown stays (`paused`), the eyes and the head stay still.

![At rest](../desktop/companion/screenshots/companion-rest.png)
![The pointer over it, its button](../desktop/companion/screenshots/companion-hovered.png)

## Moved and hidden

- **Dragged**, with the closed hand, it follows the pointer: the surface's margins to the right
  and bottom edges change as the pointer moves away from where it was pressed (`Place::moved`,
  never past the edges). Dropped, its place is kept in `$XDG_STATE_HOME/sherlockos/companion`
  (« right bottom ») and read again at the next start.
- **Hidden** by the button that shows over it under the pointer (« Masquer le compagnon »): it
  writes `companion = off` in `sherlock.conf`, the rest of the file kept, and its surface goes.
  Control Room's Sherlock page shows it again (« Compagnon à l'écran », lot A-24c).
- Only the bubble takes the pointer (`SetInputRegion`): the room around it lets the clicks
  through.

## Running

`sherlockos-session` keeps it running like the bar and the dock. It reads Sherlock's state and
`sherlock.conf` on a thread of its own every `sherlock_state::PACE` (250 ms); with
`companion = off` it has no surface at all, and comes back within 250 ms of the switch turned on
again. The model is read on the pool the first time it shows. It connects to the shell socket
(it needs layer-shell, lot D-46).

## Tests

`desktop/companion/tests/companion.rs`: the mood of each state; shown and taken away with its
setting, its button writing `companion = off` with the rest of the file kept; a drag moving it
by the pointer's move and its place kept, a press without a move keeping it; captures at rest,
hovered with its button, thinking (`companion-*` in `target/tmp`; in software the still picture
is the same for every mood). `place::tests`: never past
the edges, a place file changed by hand read sanely.
