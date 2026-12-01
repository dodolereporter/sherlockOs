# sherlock-3d

`desktop/sherlock-3d` draws Sherlock, the mascot, in 3D from `sherlock.glb`, the model of the
public repository `dodolereporter/sherlock` (lot D-30, ADR 0024). Its first user is the lock
screen (D-25b): Sherlock in a round bubble, framed on the top of his body.

## The model file

`sherlock.glb` is not in this repository (rights on the mascot, size). Get it with:

```sh
just mascot            # into ~/.local/share/sherlockos/mascot/sherlock.glb
just mascot /some/file # anywhere else
```

The recipe downloads it at the revision pinned in the `justfile` (`mascot_revision`) and checks
its SHA-256 (`mascot_sha256`); it does nothing when the file is already there and right. To
follow a new version of the model, change both values together.

The crate looks for the file, in order (`locate::candidates`):

1. the file named by `SHERLOCKOS_MASCOT`;
2. `$XDG_DATA_HOME/sherlockos/mascot/sherlock.glb`;
3. `~/.local/share/sherlockos/mascot/sherlock.glb`;
4. `sherlockos/mascot/sherlock.glb` under every folder of `$XDG_DATA_DIRS`
   (`/usr/local/share:/usr/share` when unset), where the OS installs it.

These paths can be written by the user, and the lock screen reads the model (lot D-25b):
`Model::open` reads only a regular file (links followed) of `model::MAX_FILE` (32 MiB) at most,
with that bound even if the file grows meanwhile, and decodes the textures with sides of
8 192 pixels and 256 MiB at most. Anything else is an error, and the widget shows the still
picture. The checksum of the file is not checked.

Never change the model here: it is produced by Blender scripts in its own repository.

## Seasonal outfits

Lot M-02. The model's repository dresses Sherlock for the seasons and the feasts of the year:
one file per theme in its folder `saisons/`, `sherlock-<theme>.glb`, with the skeleton and the
clips of `sherlock.glb` (plus two clips of the theme, `theme_objet` and `theme_special`, not
played yet) and its outfit: boots, sunglasses, a vest, the knitted scarf, a crown, a chef's hat…
`assets/mascot/seasons.sha256` lists the ones the OS ships, with their SHA-256 at the pinned
revision: `just mascot` downloads them to `seasons/` next to the model, and the package
`sherlockos-mascot` installs them in `/usr/share/sherlockos/mascot/seasons/`.

`season::themes(date)` gives the outfits wanted on a day, the first one first, by the calendar
of the model's boards:

| Theme | File | Days |
| --- | --- | --- |
| New Year | `nouvel_an` | 31 December to 2 January |
| Epiphany | `epiphanie` | 3 to 15 January |
| Candlemas | `chandeleur` | 2 February |
| Valentine's Day | `saint_valentin` | 14 February |
| Mardi Gras | `mardi_gras` | Monday to Sunday of Shrove Tuesday's week (Easter less 47 days) |
| Easter | `paques` | Saturday to Monday of Easter |
| May Day | `premier_mai` | 1 May |
| Music Day | `musique` | 21 June |
| Bastille Day | `quatorze_juillet` | 13 and 14 July |
| Halloween | `halloween` | 25 to 31 October |
| Christmas | `noel` | December, then the winter outfit |
| Spring, summer, autumn, winter | `printemps`, `ete`, `automne`, `hiver` | 20 March, 21 June, 23 September, 21 December |

A feast comes before its season. The fifteen outfits are in the model's repository since its
revision `68bae98d`; on 1 December, Sherlock wears his Christmas outfit. Were a file missing,
Christmas would fall back to the winter outfit, scarf on, as the advent calendar of the model's
repository does, rather than to the autumn one. A theme without its file gives way to the next one, then to
`sherlock.glb`; a new outfit of the model's repository only needs its line in
`assets/mascot/seasons.sha256` once the revision moves.

`locate::find_dressed(date)` looks for the file of each theme in `seasons/` next to every
candidate above, in their order, and `locate::open(date)` reads it, or `sherlock.glb` when it
cannot be read. Without a date, or with `SHERLOCKOS_MASCOT`, the file is taken as it is.
`season::today()` is the local date, or the one of `SHERLOCKOS_MASCOT_DATE` (`2027-04-05`), to
look at another outfit. The outfit is chosen when a program reads the model: the lock screen at
each lock, the login screen when it starts, the launcher's panel and the companion at their
first showing.

The lock screen, the launcher's panel and the companion dress him unless `seasons = off` in the
user's `sherlock.conf` (Control Room, « Sherlock », « Tenues de saison »). The login screen has
no user yet: it always does. The installer and the tests keep `sherlock.glb`.

The tests: `season`'s unit tests, on given dates (December, the turns of the seasons, the
feasts, Easter and Mardi Gras of 2027); `locate`'s, on given files; `tests/model.rs` reads every
outfit and checks its bones, its clips, and that no accessory shows at rest; `tests/captures.rs`
draws each at rest, `season-<theme>.png`, and `seasons.png`, all of them:

![The outfits at rest](../desktop/sherlock-3d/screenshots/seasons.png)

## What is in it

| Part | Content |
| --- | --- |
| Skeleton | 30 bones; `eye_L` and `eye_R` are driven by code only, `eyelid_L` and `eyelid_R` are separate |
| Mesh | One mesh, 14 primitives: position, normal, UV, color, joints, weights |
| Materials | 14, PBR in the file, drawn with fixed lights here (see Rendering): the occlusion of the hollows is baked in the vertex colors (`COLOR_0`, 16-bit, linear, 0.55 to 1) |
| Textures | 2 JPEG (the scarf's knit and its normal map, which is ignored) |
| Clips | 30: loops, entries and exits, reactions, face layers |

## Modules

| Module | Role |
| --- | --- |
| `model` | Reads the `.glb`: nodes and their bind pose, skin, vertices, materials, textures with their mipmaps, clips |
| `locate` | Where the file is looked for |
| `clip` | Samples a channel (LINEAR, STEP, CUBICSPLINE), lays a clip over a pose with a weight per bone, cross-fades two poses, computes the skinning matrices |
| `render` | The wgpu renderer: scene pass and composite pass, camera, round cut, off-screen capture |
| `headless` | A wgpu device without a window (Vulkan backend only) |
| `animator` | The moods (`Mood`) and the `Animator` that plays them frame after frame (lot D-30b) |
| `widget` | `Sherlock3d`, the iced widget (lot D-30b) |

## Playing the clips

The rules come from the model's repository (`docs/identity.md`, Sherlock, the mascot):

- A body action is sampled over the bind pose: it sets the whole body and hides the
  accessories (scale 0). Without one, every accessory shows: `repos` starts at load.
- Two actions cross-fade over 0.25 s (`Pose::blend`).
- A face layer (`cligne`, `yeux_fermes`, `bouche_parle`) is laid over the action, on the bones
  it drives only (`Clip::apply` with a mask). Never fade to a layer alone: the body would fall
  back to the T-pose.
- `yeux_fermes` ends with the eyes closed: hold its last frame, then fade back.
- Each eye plays `yeux_fermes` at a time of its own (a mask per eye): one eye closes alone.
- The clip first flattens the eye (eyelid scale Z 0.55, then 0.07), then shrinks it to 2 % in
  every direction while the arc of the closed eye rises. That 2 % still shows as a dot beside
  the arc: an eyelid under `HIDDEN_EYELID` (0.1) in every direction is set to scale 0.
- Half way along the flattening, the eye is a real half-open eye: `Peek` holds the left eye at
  the time where its height is `PEEK_OPENING` (0.65). Blending the clip's last frame at a
  weight would shrink the whole eye instead, into a dot.

## Moods

`Animator` plays a `Mood` by those rules; `set_mood` changes it, `look_at` aims the eyes,
`advance(dt)` moves time on, `pose` and `joints` give the frame.

| Mood | Body | Face |
| --- | --- | --- |
| `Idle` | `repos` | `cligne` every 2.5 to 6 s |
| `Wave` | `salut` once, then `repos` | |
| `EyesClosed` | `repos` | `yeux_fermes`, last frame held |
| `Peek` | `repos`, head rolled by 0.14 rad | `yeux_fermes` on the right eye; the left one held at 65 % of its height |
| `Sorry` | `desole` once, then `repos` | |
| `Success` | `reussite` once, then `repos` | |
| `Sleep` | `dort_entree`, then `dort`, its exit clip when it ends | |
| `Think` | `reflechit_entree`, then `reflechit`, its exit clip when it ends | |

- `Mood::from(sherlock_state::State)` is what every presence shows of Sherlock's single state
  (lot A-24e): the panel's mascot and the companion (`docs/companion.md`).
- A loop already playing goes on: `Idle`, `EyesClosed` and `Peek` share `repos`, so going from
  one to the other only moves the eyes.
- Every change of body action cross-fades from the pose shown, eased, over `FADE` (0.25 s).
- Each eye moves along `yeux_fermes` toward its target time (the end for a closed eye, the
  half-open time for the ajar one, backward too) and holds it; it reopens by a fade from
  there. The arcs of closed eyes (`eye_happy_*`) only rise late in the clip, so the ajar eye
  of `Peek` shows no arc. Blinks only come while both eyes are open.
- `look_at(Some(point))` turns `eye_L` and `eye_R` toward a point of the model's space, both
  by one rotation in the space of the head (they stay parallel and follow the head as it
  turns or leans), smoothed; `None` looks ahead again. The bones of the eyes pivot at the
  center of the head and point at the eyes along Y, 27 degrees off the face's direction:
  turning a bone slides its eye on the face by 0.85 times the angle. So the rotation is
  measured from the face's direction (+Z of `head`), never from the bone's Y axis (which made
  the eyes cross and slide onto the mouth, lot Q-50), and bounded: `GAZE_LIMIT` (0.07 rad)
  to the side, `GAZE_UP` (0.07) up, `GAZE_DOWN` (0.05) down, on an ellipse between them.
  Further, the eyes reach the mouth. A shut eye does not follow the gaze: its arc stays where
  the eye rests, above the mouth.
  The head follows the gaze part of the way (lots D-24d, M-01): it turns from where the face
  looks (+Z of the model) toward the point, by `HEAD_YAW_LIMIT` (0.436 rad, 25 degrees) to the
  side and `HEAD_PITCH_LIMIT` (0.262 rad, 15 degrees) up or down at most, on a critically damped
  spring (`HEAD_SPRING`, 6 per second: no overshoot, no jerk), on top of the body's action and
  of the tilt of `Peek` (`turn_head`); the clip keeps the body. The eyes get there first
  (exponential smoothing at 10 per second), and turn in the space of the head so turned.
  `set_head_follows(false)` (« Réduire les animations ») keeps the head still: the eyes only. So with his eyes closed, Sherlock still bends toward the
  password field while it is typed; `facing()` gives where the face looks.

## The widget

```rust
let mascot = Sherlock3d::new(model.clone()) // Option<Arc<Model>>
    .mood(Mood::Peek)
    .look_at(Some(field_center))            // relative to the widget, may lie outside
    .background(palette.system_discs[1].into())
    .width(side)
    .height(side);
```

- On the GPU, it is an `iced::widget::shader`: its `Program` keeps an `Animator` in the
  widget state and moves it on each `RedrawRequested`; its `Primitive` uploads the frame in
  `prepare` and draws the two passes in `render`, the composite limited by a scissor to the
  widget's area; its `Pipeline` keeps one renderer per widget and drops those not drawn in a
  frame (`trim`).
- It asks for the next frame `FRAME` (1/30 s) later: 30 frames per second at most. Out of the
  view it gets no event and asks for nothing; `.paused(true)` stops on the frame shown and asks
  for nothing either.
- `.cut(Cut::Circle { radius })` cuts the bubble (by default, radius 1: the disc touches the
  smaller side); `Cut::None` keeps the rectangle. `.camera(Camera::FULL_BODY)` shows the whole
  mascot.
- In software (tiny-skia), or without the model file, it shows the still picture of the design
  boards (`docs/design/images/sherlock-neutre.png`), cropped to its top square and rounded, and
  asks for no frame. It knows the renderer when drawing, as `sherlock_ui::surface` does. The
  widget cuts the picture itself, once (lot Q-33): tiny-skia ignores an image's `crop` and
  `border_radius`, and drew the whole picture past the widget. The top square, cut to a disc for
  `Cut::Circle` (its alpha, antialiased) and fitted whole and centered as the 3D disc; covered
  for `Cut::None`; drawn in a layer of the widget's bounds, so nothing shows outside it. No
  `clip` is needed around it (`tests/still.rs`).
- The gaze point is projected on a plane in front of the face (`Camera::unproject`).
- The gaze toward a pointer far to the left, above, to the right and below, as on the lock
  screen (`tests/captures.rs`; `screenshots/gaze.apng` plays them in turn):

  | Left | Up | Right | Down |
  | --- | --- | --- | --- |
  | ![](../desktop/sherlock-3d/screenshots/gaze-left.png) | ![](../desktop/sherlock-3d/screenshots/gaze-up.png) | ![](../desktop/sherlock-3d/screenshots/gaze-right.png) | ![](../desktop/sherlock-3d/screenshots/gaze-down.png) |

- `.follow_pointer(true)` (lot M-01): the eyes and the head follow the pointer while it moves
  anywhere over the widget's surface (the lock and login screens and the launcher's panel cover
  their screen), from iced's pointer events: its position only, never a key. After
  `gaze::IDLE` (5 s) without moving, or once it leaves the surface, he looks ahead again, and
  glances around now and then (`gaze::Follow`: every 4 to 9 s, for 1.2 s, within the widget's
  width and a third of its height). A point given to `look_at` comes first: the lock screen
  gives the password field while it is typed. `.head_follows(false)` under « Réduire les
  animations »: the eyes only. In software, the still picture follows nothing.

`examples/viewer` goes through the moods, one every three seconds. It opens a window: never run
it in the CI.

## Rendering

Two passes per frame:

1. **Scene.** The skinned mesh in a texture of the size of the widget, `Rgba8UnormSrgb`,
   multisampled ×4 with a 32-bit depth buffer, cleared transparent, then resolved. Color =
   (vertex color × base color × texture) × light + a soft highlight, × a darkening of up to
   18 % toward the bottom of the body (heights 1.9 down to 0.9 in the model's space), + the
   material's emission; written premultiplied. Materials are double-sided. Opaque parts first,
   then any blended part (the model has none).
2. **Composite.** The resolved texture laid over the target in premultiplied alpha, like iced,
   cut to a disc (`Cut::Circle`, one pixel of antialiasing) or not, over a drop shadow and an
   optional background. The shadow is the mascot's silhouette moved right and down (2.5 % and
   4.5 % of the smaller side, the light of the reference renders comes from the top left),
   blurred over 5 % with 24 linear taps, at 28 % opacity. When the target has no sRGB format
   (iced with web colors), the shader encodes to sRGB itself.

The vertex colors only hold the occlusion of the hollows: the relief of the reference renders
of the model's repository (Blender, `sherlock_views.py`) comes from a key, a fill and a back
light. The scene shader has the same three, fixed to the camera (directions in the camera's
space, from the light positions of `place_lights`), and nothing that moves or casts a shadow:

| Light | Direction | Strength | Note |
| --- | --- | --- | --- |
| Ambient | | 0.50 | The light world of the reference |
| Key | top left, in front | 0.70 | Large and soft: a Lambert that wraps 0.45 past the terminator |
| Fill | right, in front | 0.18 | |
| Back | top right, behind | 0.35 | Only on the edges that turn away from the viewer: lifts the outline off a dark background |

The highlight is a Blinn-Phong of the key, from the material's roughness: sharp and visible
on the eyes (0.3), a faint wide sheen on the cap (0.92). The cost is a few products per pixel,
in the same pass: no extra draw, and still 30 frames per second at most.

`Camera::UPPER_BODY` frames the cap, the face, the scarf and the top of the body, legs out of
the frame, with a margin between the pompom and the top of the bubble; `Camera::FULL_BODY` the
whole mascot.

The renderer uses the wgpu of iced (`=27.0.1`, Vulkan only, ADR 0018). A program picks the
driver first (`sherlock_ui::gpu::Choice`): only the AMD chip that drives the screen, never the
NVIDIA card.

## Tests

```sh
just mascot
cargo test -p sherlock-3d
```

| Test | What it checks |
| --- | --- |
| `tests/model.rs` | Counts of bones, clips, primitives, materials, textures; no clip drives the eyes; sampling on and between keys; `yeux_fermes` ends closed; the bone mask closes one eye; cross-fade; skinning |
| `tests/offscreen.rs` | Renders off screen and checks pixels: transparent corners, opaque face, antialiased edges, nothing outside the bubble, its background inside |
| `tests/animator.rs` | `repos` at start with the accessories hidden; `Peek` closes `eyelid_R` only, `eyelid_L` ajar, head tilted; `Peek` holds the left eye at 65 % of its height, as wide as an open eye; on every frame of `EyesClosed` and `Peek`, with or without a gaze, an eye whose arc is out is hidden; the ajar eye shows no arc; from `EyesClosed` to `Peek` the left eye opens half way; closed eyes hold, then reopen by a fade; a reaction fades in without a jump and `repos` comes back; `Sleep` enters, loops and leaves by its exit; the gaze turns within its limit; in every mood and for every gaze, each eye stays within 0.07 of its socket on the head, no eye nor arc covers the mouth, the two open eyes turn by the same rotation, and a far point ahead leaves them where they rest; the head bends toward the field below, eyes closed, within its limit, and comes back ahead |
| `src/gaze.rs` | The pointer followed while it moves, ahead once it rests 5 s or leaves, a glance within its reach that comes and goes, a point that is not one ignored |
| `tests/animator.rs` (M-01) | A far pointer to each side, above and below: the face turns toward it within 25 and 15 degrees, back ahead without a target; the head still with `set_head_follows(false)` |
| `tests/captures.rs` | Captures rest, wave (mid-gesture), eyes closed, peek and sorry in the bubble, then rest and peek looking at the field below (`*-champ-*.png`), dark and light, at 170 and 340 pixels, and checks that the eyes differ; then the pointer's gaze to the left, right, above and below (`gaze-*.png`), then 8 frames of `EyesClosed`, of `EyesClosed` while the head bends toward the field below (`seq-frappe-*.png`), and of `Peek` looking at the field below (`seq-*.png`), with no reflection left once the eyes are shut |

Without the model, or without a Vulkan driver, the tests say why and pass.
`SHERLOCK_3D_REQUIRE=1` turns that into a failure: the CI sets it, downloads the model with
`just mascot` and installs Mesa's software Vulkan driver (lavapipe). `tests/offscreen.rs` picks
the AMD chip as the shell does, or else lavapipe, never another driver; it runs without libtest's
harness since it changes the environment, like `tests/captures.rs`. Captures go to
`target/tmp/sherlock-3d/`, never into the repository.
