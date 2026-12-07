# Veil UI guidelines

The rules every Veil screen follows, on desktop and phone. Built from the whole-UI concept in
[`ui-concept/`](ui-concept/) (drawn December 2026). Visual version:
[`guidelines/index.html`](guidelines/index.html).

**How to read this.** Rules have IDs (`LAY-03`). **Must** and **never** are strict. **Prefer**
leaves room for a reason, which goes in the PR. When a rule and a concept screen disagree, the
rule wins and the screen is the bug. Cite rule IDs in reviews and commit messages.

**Palette status: TBD.** Colours below are the current values. Use the token names, never the
hex, so a palette change is one edit in `crates/veil-app/src/theme.rs`.

---

## 1. Principles

| ID | Rule |
|---|---|
| PRI-01 | **Less, but better** (Rams). Every element must serve the task on this screen. If it is not needed every time, it is not on screen: it opens on demand. |
| PRI-02 | **One primary action per screen.** Exactly one accent-filled button. Everything else is raised, a link or an icon. |
| PRI-03 | **The content is the screen.** In a call the people are the screen; in pre-join the preview is. Chrome floats over or beside it, small. |
| PRI-04 | **Calm by default.** No permanent rails, badges, banners or counters on Home or in a call. Use a dot, a chip or a toast instead. |
| PRI-05 | **Short on screen, detail on demand.** Labels are a few words. Explanations go in a tooltip, an info icon or the next step. |
| PRI-06 | **Good defaults over settings.** Changes apply straight away. Never add a Save button to settings. |
| PRI-07 | **Same thing, same look, everywhere.** Reuse the parts in section 6. A new part needs a new rule here first. |
| PRI-08 | **Trust is visible but quiet.** Encryption, verification and demo state are always shown, as one icon or chip, never as a paragraph. |

---

## 2. Colour (TBD)

Source of truth: `crates/veil-app/src/theme.rs`. Concept copy: `ui-concept/kit.py`.

### Surfaces, darkest to lightest

| Token | Hex | Use |
|---|---|---|
| `PAGE` | `#17161C` | Behind everything. Screen background. |
| `SURFACE` | `#222129` | Panels, sheets, dialogs, menus, the control bar, grouped lists. |
| `TILE` | `#292831` | Video tiles with no picture, list groups on a sheet, segmented tracks. |
| `RAISED` | `#2E2D37` | Inputs, idle buttons, toasts, cards on a surface. |
| `RAISED_HOVER` | `#3A3945` | Hovered raised items. |
| `LINE` | `#3D3B47` | 1 px borders and separators. Never a fill for content. |

### Text

| Token | Hex | Use |
|---|---|---|
| `TEXT` | `#F3F2F7` | Titles, body, labels. |
| `MUTED` | `#A7A5B4` | Secondary text, values, section headings, idle icons. |
| `LINK` | `#8683F5` | Text links and link icons (same value as `ACCENT_HOVER`). |

### Meaning

| Token | Hex | Means | Never use for |
|---|---|---|---|
| `ACCENT` | `#6E6AF0` | The one main action, selected state, unread dot, ticks, switch on. | Decoration, headings, second buttons. |
| `DANGER` | `#D13438` | Leave, decline, remove, a muted microphone, errors. | Warnings that are not destructive. |
| `SPEAKING` | `#4CC38A` | Speaking ring, encrypted lock, ready and good states. | Buttons. |
| `WARN` | `#E8B34B` | Demo, relayed, someone waiting, weak network. | Errors. |

### Tinted fills (derived)

| Name | Value | Use |
|---|---|---|
| Danger tint | `#4A2A30` | Mic button while muted (icon in `DANGER`). |
| Warn tint | `#3A3222` | Demo chip (text in `WARN`). |
| Scrim | `#000000` at 55 % | Behind dialogs and sheets. |
| Tile label | `#000000` at 45 % | Name label on a video tile. |

### Colour rules

| ID | Rule |
|---|---|
| COL-01 | Must use tokens. Never write a hex value in a screen. |
| COL-02 | Never use colour alone to carry meaning. Pair it with an icon, shape or word (muted mic = red **and** slashed glyph). |
| COL-03 | One accent fill per screen (see PRI-02). Accent text links do not count. |
| COL-04 | Red means it ends, removes or failed. Amber means "look at this". Green means good. Nothing else gets these colours. |
| COL-05 | Dark only for now. Never hard-code a dark assumption that blocks a later light theme (no black text baked into images). |

**Known contrast gaps (fix when the palette is final):** `TEXT` on `ACCENT` is 3.8:1 and `DANGER`
text on `SURFACE` is 3.2:1. Both pass for large or bold text only, so labels on accent and red
buttons must be 14 px semibold or larger, and red text links must be 14 px or larger. Target
4.5:1 for all body text in the final palette.

---

## 3. Type

Font: the system UI font (Segoe UI on Windows, SF on macOS, Roboto on Android, DejaVu Sans
fallback on Linux). Never bundle a text font. Weights: **400** regular, **600** semibold only.

| Role | Size / weight | Colour | Example |
|---|---|---|---|
| Page title | 30 / 600 | `TEXT` | Settings, Connection check, phone large titles |
| Screen title | 24 / 600 | `TEXT` | Your name on Home, "New call" on pre-join |
| Panel title | 22 / 600 | `TEXT` | People, Chat |
| Dialog title | 18 / 600 | `TEXT` | Leave the call |
| Sheet title (phone) | 17 / 600 | `TEXT` | Security |
| Call header title | 16 / 600 | `TEXT` | Weekly sync |
| Body, rows, inputs | 15 / 400 | `TEXT` | Row labels, field values |
| Buttons | 14 / 600 | on fill | New call, Admit |
| Secondary | 14 / 400 | `MUTED` | Device line, captions |
| Small | 13 / 400 | `MUTED` | Tile names, hints, chips |
| Section heading | 12 / 600, UPPERCASE | `MUTED` | TODAY, IN THIS CALL · 5 |

| ID | Rule |
|---|---|
| TYP-01 | Use only the sizes above. A new size needs a new role here. |
| TYP-02 | One title per screen or panel. No subtitles under titles unless they state status ("Default · Internet + local · just now"). |
| TYP-03 | Section headings are uppercase by style only. Write them in sentence case in code. |
| TYP-04 | Never centre more than two lines. Long text is left aligned and at most 70 characters wide. |
| TYP-05 | Numbers that change (timers, counts) use tabular figures where the font has them, so they do not jump. |

---

## 4. Space, size and shape

### Spacing scale

`4 · 8 · 12 · 16 · 20 · 24 · 32 · 48 · 64`. Never use other values.

| Use | Value |
|---|---|
| Between items in a row, icon to label | 8 |
| Between tiles, between paired buttons, between grouped blocks | 12 |
| Inside panels and dialogs, phone screen edge | 16 to 24 |
| Between unrelated sections | 32 |
| Desktop screen edge | 28 (call header), 24 minimum |

### Corners (restrained, continuous)

| Shape | Radius |
|---|---|
| Small labels (tile name), highlighted list rows | 6 |
| Buttons, inputs, toasts, segmented controls, cards inside a sheet | 10 |
| Video tiles, side panels, dialogs, menus, list groups | 12 |
| Control bar | 14 |
| Phone bottom sheets (top corners) | 16 |
| Chips, switches, grabbers, avatars, dots | full capsule or circle |

These are the radii the concept renders (`soft()` in `ui-concept/kit.py` maps every drawn shape
to them).

| ID | Rule |
|---|---|
| SHP-01 | Corners use continuous smoothing (0.6) where the renderer allows. |
| SHP-02 | Only chips, switches, grabbers and avatars are capsules or circles. A button is never a capsule. |
| SHP-03 | No shadows on desktop surfaces. Separate layers with fill steps (`PAGE` → `SURFACE` → `RAISED`) and a 1 px `LINE` border on floating layers. |
| SHP-04 | No gradients, no glass, no blur. Flat fills only. |

### Sizes

| Item | Desktop | Phone |
|---|---|---|
| Primary button height | 52 (screen), 48 (panel), 44 (dialog pair) | 52 |
| Compact button | 32 to 38 | 44 minimum |
| Icon button | 46 (control bar), 40 (screen corner), 32 to 36 (close, inline) | 48 (control bar), 44 minimum |
| Input height | 44 to 52 | 52 |
| List row | 52 | 48 |
| Menu row | 38 | 48 |
| Home column | 320 wide, centred | screen width minus 32 |
| Side panel | 344 wide, 16 from edges | bottom sheet |
| Dialog | 440 to 460 wide, centred | bottom sheet or full screen |

| ID | Rule |
|---|---|
| SIZ-01 | Touch targets on phone are 44 × 44 or larger. The hit area may be larger than the drawn shape. |
| SIZ-02 | Desktop reference frame is 1280 × 800; phone is 390 × 844. Layouts must still work at 1024 × 640 and 360 × 640. |

---

## 5. Layout

| ID | Rule |
|---|---|
| LAY-01 | **Home** is one centred column: logo, name, primary action, join field, one link, today's meetings (at most 3), setup chip at the bottom. Settings is a gear in the top right. Nothing else. |
| LAY-02 | **Page screens** (Settings, Connection) have a back link top left (chevron + where it goes), a large title, then grouped lists. |
| LAY-03 | **Call**: a quiet header top left (title, lock, timer, chip if needed), the tile grid, one floating control bar at the bottom centre. Nothing in the corners. |
| LAY-04 | **Side panels** (People, Chat, Security, Effects) float on the right with 16 px margins and shrink the grid. One panel at a time. Title top left, close top right, main action pinned at the bottom. |
| LAY-05 | **Dialogs** sit centred over a scrim. Close top left, title centred, buttons at the bottom. Use a dialog only for a decision that blocks the task. |
| LAY-06 | **Phone**: title at the top, actions at the bottom in thumb reach. Panels become bottom sheets with a grabber and **Done** top right. |
| LAY-07 | Content goes where the eye goes first: the most used thing is largest and most central. |
| LAY-08 | Never add a new screen if a sheet, menu or panel on the current screen does the job. |
| LAY-09 | Empty space is fine. Never fill it with tips, promos or stats. |

---

## 6. Components

Each part below has one look. Reference code: `ui-concept/kit.py`, `parts.py`, `mkit.py`. App
code: `crates/veil-app/src/widgets.rs`, `screens/`, `mobile/`.

### Buttons

| Kind | Fill | Text | Use |
|---|---|---|---|
| Primary | `ACCENT` | `TEXT`, 600 | The one main action. Optional leading glyph. |
| Secondary | `RAISED` | `TEXT`, 600 | Cancel, Decline, second choices. |
| Danger | `DANGER` | `TEXT`, 600 | Leave only. Other destructive actions are red text links. |
| Link | none | `LINK`, 400 | Low-weight actions: Options, Calendar, Find nearby calls. |
| Danger link | none | `DANGER`, 400 | Destructive, rare: End call for everyone, Replace device key. |
| Icon | `RAISED` | `TEXT` or `MUTED` glyph | Toggles and tools. Must have a tooltip. |

- BTN-01: In a pair, both buttons have the same width. The main one is on the **right**.
- BTN-02: A destructive choice inside a dialog is a red link **below** the pair, never one of the pair.
- BTN-03: Toggle state shows in fill and glyph together (mic off = danger tint + slashed mic).
- BTN-04: Labels are verbs or verb phrases: "Join now", "Copy invite link", "Hand over and leave". Never "OK", "Yes", "Submit".

### Control bar (call)

Order, left to right: **media** (mic, camera, share, reactions) · divider · **conversation**
(chat, people, more) · gap · **Leave** (red, own button, glyph + label).

- BAR-01: Sized by its buttons, centred, floating 20 px above the bottom edge. `SURFACE` fill, `LINE` border, radius 14.
- BAR-02: Unread chat is an `ACCENT` dot; someone waiting is a `WARN` dot. Never a number badge.
- BAR-03: Never add a button to the bar. New tools go in **More**.
- BAR-04: Phone: one row of six 48 px buttons, Leave last.

### Video tile

- `TILE` fill, radius 12, avatar centred when there is no picture.
- Name label bottom left on black 45 %, 13 px; muted mic glyph in `DANGER` before the name.
- Speaking: 2 px `SPEAKING` ring. No other border on tiles.
- Grid fills the height down to the bar; tiles never taller than 4:3; an odd last row is centred.

### Inputs

- `RAISED` fill, radius 10, 44 to 52 high, 16 px inner padding, placeholder in `MUTED`.
- An inline action sits inside the field on the right (Join arrow on Home), so no separate button.
- Errors show one line under the field in `DANGER`, saying what happened and what to do.

### Grouped list (settings)

- Rows in a `SURFACE` (or `TILE` on a sheet) group, radius 12, separators inset 20 px.
- Row: label left (`TEXT`), value right (`MUTED`), then one trailing control: chevron, switch or tick.
- Switches, never checkboxes. Segmented controls, never dropdowns, for 2 to 4 choices.
- A section heading (12 px uppercase) sits above each group.

### Menus

- `SURFACE`, radius 12, `LINE` border, opened from the button that owns it.
- Row kinds: heading, tick row, value row with chevron, slider, switch, segmented, red row, separator.
- MEN-01: A menu changes things in place. Anything needing more than one step opens a panel or dialog.

### Panels and sheets

- See LAY-04 and LAY-06. One job per panel ("A sheet with one job: verify people").
- Lists grow per item on demand (expand a person to swap codes) so the list stays short.

### Toasts

- `RAISED`, radius 10, `LINE` border, 44 high, centred near the bottom, above the bar.
- One line, at most one quiet action. Goes away by itself after about 4 seconds; never needs dismissing.
- TST-01: Use a toast for news that needs no decision (someone joined, link copied). Never for errors that block.

### Chips and dots

- Status chip: `SURFACE`, capsule, 36 high, dot + short text + chevron if it opens something (setup chip).
- Demo chip: warn tint fill, `WARN` text, "Demo". Always visible in a demo call.
- Dots: 8 px. Never put numbers or text in a dot.

### Avatars

- Circle, initials in `TEXT` 600 at 36 % of the diameter. Colour comes from the person, not the role.
- Sizes: 112 (own preview), 84 (tile), 64 (small tile), 36 (list row).

### Progress

- A spinner plus an ellipsis line: "Connecting to the host…". Always offer Cancel or Leave.
- Long waits state who you are waiting for: "Waiting for the host to let you in".

---

## 7. Icons

Segoe Fluent Icons on Windows, the bundled Phosphor subset elsewhere (`crates/veil-app/src/icons.rs`).
Sizes: 16 to 18 in buttons, 13 to 14 inline with text, 10 to 12 for chevrons.

| Meaning | Glyph | Meaning | Glyph |
|---|---|---|---|
| Microphone / muted | mic / mic-off | Camera | video |
| Share screen | share (monitor) | Reactions | smile |
| Chat | chat | People | people |
| More | more (…) | Leave | hangup |
| Encrypted | lock | Verified | shield |
| Settings | gear | Opens more | chevron right |
| Back | chevron left | Close | × |
| Copy | copy | Nearby | wifi |

- ICO-01: One glyph per meaning across the app. Never reuse a glyph for something else.
- ICO-02: Every icon-only button has a tooltip (desktop) and an accessible name (all platforms).
- ICO-03: Never draw an icon or a logo by hand. Use the font glyph or the real asset (`tools/make-icons.py`).

---

## 8. Words

Plain UK English, sentence case, calm. Write like a person helping a friend.

| ID | Rule | Do | Don't |
|---|---|---|---|
| WRD-01 | Labels: 1 to 3 words. | Copy invite link | Click here to copy your invite link |
| WRD-02 | Buttons say what happens. | Hand over and leave | OK |
| WRD-03 | Errors: what happened, then what to do. One or two short sentences. | This link has expired. Ask for a new one. | Error 410: invite token invalid |
| WRD-04 | No jargon on screen. Technical detail goes in Stats or the connection report. | Your firewall may block guests | Inbound UDP 49152 blocked |
| WRD-05 | No placeholders that teach syntax. Show a real value or a plain hint. | Paste an invite link | KEY@HOST:PORT |
| WRD-06 | No em dashes. Use a full stop, a comma or the middle dot ` · ` between facts. | Default · Internet + local | Default — Internet + local |
| WRD-07 | Never blame the person. Never say "simply" or "just". | Couldn't reach the host | You entered a wrong link |
| WRD-08 | In-progress text ends with an ellipsis character `…`. | Searching… | Searching... |
| WRD-09 | Say "you" and "your", never "the user". Name people by name. | Alex Morgan is hosting | The host user |
| WRD-10 | Security wording is exact, never stronger than the truth. | Not verified. The host still admits you. | Secure |
| WRD-11 | Dates UK style, times 24-hour: `07/12/2026`, `14:00`. | | |

---

## 9. States and feedback

Every interactive part must define: **idle, hover, pressed, focused, disabled, loading, error**.

| State | Rule |
|---|---|
| Hover | Raised → `RAISED_HOVER`; accent → `ACCENT_HOVER`; danger → `DANGER_HOVER`. No size change. |
| Pressed | One step darker than idle, for the press only. |
| Focus | A 2 px `LINK` ring outside the shape, shown for keyboard focus only. Never removed. |
| Disabled | Prefer hiding the action or explaining why in a tooltip. If shown: `MUTED` text, no hover. |
| Loading | Keep the layout; swap the label for a spinner + ellipsis text. Never block the whole screen. |
| Empty | One quiet line ("No more meetings today") and the next action. No illustrations. |
| Error | Inline, next to its cause, in `DANGER`. A full screen only when the call cannot go on (Removed, Not let in). |

- STA-01: Every async action shows feedback within 100 ms.
- STA-02: Call-ending screens offer exactly two choices (for example, Rejoin and Home).
- STA-03: Reconnecting keeps the call on screen, dimmed, with one line of status.

---

## 10. Motion

- MOT-01: 150 to 200 ms, ease-out, for panels, sheets, menus and toasts. Nothing longer than 300 ms.
- MOT-02: Motion explains where something came from (a sheet rises from the bottom). Never decorative.
- MOT-03: Respect the system's reduce-motion setting: fade instead of slide.

---

## 11. Accessibility

| ID | Rule |
|---|---|
| A11Y-01 | Everything works by keyboard. Tab order follows reading order. Escape closes the top layer. |
| A11Y-02 | Every control has an accessible name and role (AccessKit). Icon buttons use their tooltip text. |
| A11Y-03 | Contrast: 4.5:1 for body text, 3:1 for large text and UI shapes. See the known gaps in section 2. |
| A11Y-04 | Never meaning by colour alone (COL-02). |
| A11Y-05 | Text scales with the system setting up to 200 % without clipping. Labels may wrap; buttons grow. |
| A11Y-06 | Speaking and other live changes are announced politely, not on every frame. |

---

## 12. Platforms

Windows, macOS, Linux and Android (iOS later). One design, native details.

| ID | Rule |
|---|---|
| PLT-01 | Fonts and icons come from the system (section 3, 7). |
| PLT-02 | Keyboard shortcuts use Ctrl on Windows and Linux, Cmd on macOS. Show them in tooltips. |
| PLT-03 | Phone uses the mobile parts (`crates/veil-app/src/mobile/`): sheets, bottom actions, 44 px targets. Never shrink the desktop layout. |
| PLT-04 | A feature that needs a system permission must have a working path on all desktop platforms, plus a plain "Open settings" fallback. |

---

## 13. Adding a new screen or feature

1. Find the nearest existing screen in [`ui-concept/`](ui-concept/) and copy its structure.
2. Decide the **one** primary action (PRI-02).
3. Place the entry point: a link, a menu row or **More**. Never a new permanent element (PRI-04, BAR-03).
4. Build from section 6 parts only. Need a new part? Add its rule here in the same PR.
5. Draw desktop **and** phone before coding (FigCraft, `ui-concept/*.py`), then add them to the slide show (`deck.py`).
6. Write the words last and cut them by half (section 8).
7. Run the checklist below.

### Review checklist

- [ ] One accent button on the screen.
- [ ] No new permanent chrome on Home or in the call.
- [ ] Only tokens, type roles, spacing values and radii from this file.
- [ ] Buttons are verbs; labels are 1 to 3 words; no em dashes; no jargon.
- [ ] Errors say what happened and what to do, next to their cause.
- [ ] All states defined: hover, pressed, focus, disabled, loading, empty, error.
- [ ] Keyboard path works; every icon button has a name and tooltip.
- [ ] Phone version uses a sheet and bottom actions; targets are 44 px or more.
- [ ] Works at 1024 × 640 and 360 × 640, and at 200 % text.
- [ ] Desktop and phone drawings added to the concept and slide show.

---

## Gaps between this guide and the app today

The concept is the target. These differ in `veil-app` and should move to the guide:

- `theme.rs` has one `RADIUS` of 8. The guide uses 6, 10, 12, 14, 16 by shape (section 4).
- `LINK` is not a separate token in `theme.rs`; it reuses `ACCENT_HOVER`.
- Danger tint, warn tint, scrim and tile label values live only in the concept scripts.
- Focus ring, pressed state and motion timings are defined here first; the app does not yet match.
