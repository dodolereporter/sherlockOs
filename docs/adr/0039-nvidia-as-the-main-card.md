# ADR 0039: The NVIDIA card as the card that renders, when its screen is the one in use

- Status: accepted (2026-11-28)
- Date: 2026-11-28
- Lot: D-40

## Context

On the reference laptop the AMD chip renders the desktop and drives the internal screen. The
NVIDIA card is only opened to show the HDMI screen (ADR 0037). Each frame of that screen is drawn
on the AMD chip, crosses PCIe and is imported into the NVIDIA card. When the author projects on
the HDMI screen alone, or works with the lid closed on an external screen, the laptop's screen is
out of use. The NVIDIA card is awake anyway, and every frame still takes the longest way. The
author wants the NVIDIA card to render in that case. He also wants to choose it himself.

The renderer, the scene and every texture belong to one EGL context. Switching the rendering
card while the session runs would mean rebuilding all of them and importing every client's
buffers again. The compositor has never done that.

## Decision

**Chosen once, when the session opens.** The setting `main-card` in
`~/.config/sherlockos/graphics.conf` takes one of three values:

- `auto` (the default);
- `integrated`;
- `nvidia`.

Control Room shows it on its « Écrans » page, only on a machine with an NVIDIA card. It says that
a change counts from the next session. For one session, from a console, `SHERLOCKOS_MAIN_CARD`
overrides the file.

**What `auto` looks at, all of it without waking a card:**

- whether a screen is plugged into the NVIDIA card, from its connector status in `/sys`;
- whether the lid is closed, from `/proc/acpi/button/lid/*/state`;
- whether the saved screens' setting (`displays.conf`) leaves the laptop's screen out of use:
  - the internal screen of the integrated chip (`eDP`, `LVDS`, `DSI`) is saved switched off; or
  - the screen plugged into the NVIDIA card was last projected on alone (Super + P, « Écran
    secondaire seul »).

  The screens are recognised by the EDID the kernel keeps in `/sys`.

The NVIDIA card renders when a screen is plugged into it and the laptop's screen is out of use.
It also renders when it is the only card. Otherwise the integrated chip renders, as before.

**NVIDIA's own driver only.** The NVIDIA card renders only when it is bound to `nvidia` and
`nvidia-drm` drives the screens (`modeset=Y`). With nouveau, without a driver or without modeset,
the integrated chip renders, whatever the setting, and the log says why. If opening the NVIDIA
card fails at any step (DRM, GBM, EGL, renderer), the card goes back to the seat. The integrated
chip then renders in the same session.

**The roles swap; nothing else changes.** When the NVIDIA card renders:

- the integrated chip becomes « another card » in the sense of ADR 0037: it is opened while a
  screen is plugged into it, and its screens are drawn on the NVIDIA card into linear buffers it
  imports;
- the EGL libraries are not restricted to Mesa's (`mesa.rs`), since NVIDIA's are needed and the
  card is awake anyway. Xwayland keeps its GBM backends without NVIDIA's.

## Consequences

- Projecting on the HDMI screen alone, or working with the lid closed, draws straight on the card
  that shows the screen: no import, no copy across PCIe.
- The NVIDIA card stays awake for the whole session it renders, even after its screen is
  unplugged: the integrated chip only takes over at the next session.
- The shell's programs still choose their Vulkan driver from the chip that drives the boot screen
  (ADR 0018). Their buffers come from the AMD chip, and the compositor on the NVIDIA card imports
  them. Mesa's Wayland WSI copies them into linear buffers when the compositor's main device is
  another one.
- The internal screen, when it stays lit (lid open, `nvidia` chosen), takes the PRIME path in the
  other direction: NVIDIA → AMD, linear.
- Closing the lid still locks the session and turns every screen off (lot D-25a3): working lid
  closed on an external screen needs its own lot.

## What would make us reconsider

- The NVIDIA card freezes the machine or fails to render at session start on the reference
  laptop. Then the default becomes `integrated`; the setting and its fallback stay.
- Client buffers from the AMD chip fail to import into NVIDIA's EGL. Then the shell renders on
  the NVIDIA card when it is the main card: `sherlock_ui::gpu` follows the compositor's choice.
- Switching cards while the session runs (lid closed or opened, screen plugged in or out) is
  asked for. Then the renderer must be rebuilt live, with every texture.
