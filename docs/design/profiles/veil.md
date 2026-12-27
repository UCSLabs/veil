# Veil profile

Core: the shared UI guidelines, kept in `brand-identity/ui-guidelines/` in the private `UCSLabs/keystone-business` repository (ask a maintainer for access). This file adds to
them; it never overrides.
Drawings: [`../ui-concept/`](../ui-concept/) and its [slide show](../ui-concept/slideshow/index.html).

## Values set

- `accent`: core value.
- Logo: the real asset from `tools/make-icons.py`, one colour, drawn in `text` (white in dark, near black in light, COL-07).
- Theme code: `crates/veil-app/src/theme/tokens.rs` maps core tokens as below. The parts built on
  them are in [`../ui-parts.md`](../ui-parts.md).

| Core token | Name in `theme` |
|---|---|
| `page`, `surface`, `raised`, `raised-hover`, `raised-pressed`, `line` | `PAGE`, `SURFACE`, `RAISED`, `RAISED_HOVER`, `RAISED_PRESSED`, `LINE` |
| `inset` | `TILE` |
| `text`, `muted`, `link`, `on-fill`, `danger-text` | `TEXT`, `MUTED`, `LINK`, `ON_FILL`, `DANGER_TEXT` |
| `accent`, `accent-hover`, `accent-pressed` | `ACCENT`, `ACCENT_HOVER`, `ACCENT_PRESSED` |
| `danger`, `danger-hover`, `danger-pressed` | `DANGER`, `DANGER_HOVER`, `DANGER_PRESSED` |
| `success`, `warn` | `SPEAKING`, `WARN` |
| `danger-tint`, `warn-tint`, `switch-off` | `DANGER_TINT`, `WARN_TINT`, `SWITCH_OFF` |
| `person-1` to `person-5` | `PEOPLE`, chosen by `person_colour` |
| `scrim`, `overlay-label` | `SCRIM`, `OVERLAY_LABEL` |

## Screens

| Screen | Pattern | Primary action |
|---|---|---|
| Home | Start (LAY-01), with today's meetings and nearby calls in a card beside it. One column in a narrow window | New call |
| Pre-join | Two columns: the preview with the effects under it, and the devices, settings and main button beside it. One scrolling column in a narrow or low window | Join now |
| Call | Workspace (LAY-03) | none: Leave is the danger action |
| Calendar | Workspace (LAY-03) | New meeting |
| People, Chat, Security | Side panel (LAY-04) | Admit, Send, none |
| Effects, Audio, Video | Side panel (LAY-04), so the stage moves over | none |
| More | Menu (MEN-01) | none |
| Settings, Connection | Page (LAY-02), in two columns. One column in a narrow window | none |
| Connection check | Page (LAY-02) | none |
| Leave the call, Update, Nearby code | Dialog (LAY-05) | Hand over and leave, Update, Join |
| Call ended, Removed, Not let in | Start, two choices (STA-02): the mark, with the words and both buttons beside it. One column in a narrow window | Back to home |

Home's list is today's meetings (at most 3, including the due-meeting capsule; the capsule's
Start or Join stays secondary so Home keeps one accent button, PRI-02). Its status chip is the
connection setup, in the corner across from Settings.

## Action bar (the control bar)

Groups, left to right: **media** (microphone, camera, share screen, reactions) · divider ·
**conversation** (chat, people, more) · **Leave** apart, as the danger button with its label.

| ID | Rule |
|---|---|
| VEIL-01 | Microphone off: `danger-tint` fill with the crossed microphone in `danger-text`. |
| VEIL-02 | Chat unread: `link` dot. Someone in the lobby: `warn` dot on People. |
| VEIL-03 | The arrows beside the microphone and the camera, and Effects, each open a side panel. One panel is open at a time. Data use is in the Video panel and in More. |
| VEIL-09 | Nothing is laid over a picture that can stand beside it. On Pre-join the preview has nothing on it but what is wrong with it; in a call, only names, the notes and the menu on a person. |

## Call view

| ID | Rule |
|---|---|
| VEIL-04 | Header: call title, lock (`success` when encrypted, opens Security), timer, the Demo chip in demo calls, and a quiet, dismissible due-meeting reminder chip when a scheduled call is within five minutes of starting (or late grace) and there is room. Nothing else. |
| VEIL-05 | Each person is a media card: avatar when the camera is off, name label with the crossed microphone when muted, named "Muted" for screen readers. "(You)" after your own name. |
| VEIL-06 | Whoever is speaking gets the 2 px `success` ring. Never more than the active speakers. |
| VEIL-07 | Tiles are never taller than 4:3. |
| VEIL-08 | Demo calls always show the Demo chip (`warn-tint`, "Demo"). Never a banner. |

## Extra parts

- **Lobby card** (People panel): the waiting person, "Waiting · 0:22" in `warn`, Decline
  (secondary) then Admit (on the right, BTN-01). Lobby cards come first in the panel, longest
  wait at the top. Only that top card's Admit is primary; every other Admit is secondary, so the
  screen keeps one accent button (PRI-02, COL-03).
- **Verify row** (Security): person, state on the right ("Not verified"), expands to code
  swapping. One person expands at a time.
- **Signal bars**: three bars in `success`, `warn` or `danger` for connection quality, always
  with the person's name.

## Extra glyphs

| Meaning | Glyph |
|---|---|
| Microphone / off | mic / mic crossed |
| Camera | video camera |
| Share screen | monitor |
| Reactions | smile |
| Leave | handset |
| Nearby calls | wifi |
| Raised hand | hand |

## Words

| Say | Not |
|---|---|
| call | meeting room, session |
| invite link | token, URL, key |
| host, guest | server, client, peer |
| lobby, admit, decline | queue, accept, reject |
| verify, code | fingerprint, safety number |
| relay | TURN server |
| Leave, End call for everyone | Hang up, Terminate |

## Gaps

Where `veil-app` does not yet match the core and this profile:

- Only the Call ended screen uses the shared parts. Every other screen has the new colours but
  still the older shapes: `RADIUS` for every corner, focus rings of their own, and no pressed state.
- `interact_size.y` is 34 (core: inputs 44 to 52, rows 52) and `FORM_WIDTH` is 512 (core start
  column: 320) on the screens not yet redrawn.
- Motion timings are not in the code.
- Avatars use the core's five colours, picked by the person's ID on tiles, People and Security. The
  lobby, chat and asks to verify still pick by the display name.
- The phone's `PRIMARY`, `SELECTED`, `ON_SELECTED` and `LINK` in `mobile/widgets.rs` are now other
  names for core tokens. They go when the last phone screen moves to the parts.
- Demo calls draw a full-width banner (`screens/call.rs`), not the Demo chip (VEIL-08).
- The call header also holds the connection report, the group and focus switch, stats, Invite
  and People (`screens/call_top.rs`). VEIL-04 and LAY-03 allow only title, lock, timer, the
  Demo chip, and a due-meeting reminder chip.
- Dark only. `theme/tokens.rs` has no light values and there is no System · Light · Dark
  setting (COL-06). The logo is fixed white (`LOGO`), so it would vanish in light (COL-07).
- The concept drawings in `ui-concept/` are dark only. Draw light versions of the key screens
  before building the light theme.
