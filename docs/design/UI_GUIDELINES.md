# UI guidelines

A shared design system for desktop and phone apps. Any app can adopt it. Veil is the first
app to use it; its own rules live in [`profiles/veil.md`](profiles/veil.md).

- Visual version: [`guidelines/index.html`](guidelines/index.html)
- Tokens for code: [`tokens.json`](tokens.json)
- Reference drawings: [`ui-concept/`](ui-concept/) (Veil, December 2026)

**How to read this.** Rules have IDs (`LAY-03`). **Must** and **never** are strict. **Prefer**
leaves room for a reason, which goes in the PR. Cite rule IDs in reviews and commits.

**Two layers.**

| Layer | Where | Who changes it |
|---|---|---|
| **Core** | This file and `tokens.json` | Changes here apply to every app. Propose them in this repo. |
| **Profile** | `profiles/<app>.md` | One app. May add rules and pick values marked *app may set*. Never overrides a core rule. |

When a profile and the core disagree, the core wins. When a drawing and a rule disagree, the
rule wins and the drawing is the bug.

**Palette status: TBD.** Dark and light themes. Use token names, never hex, so a palette change is one edit.

---

## 1. Principles

| ID | Rule |
|---|---|
| PRI-01 | **Less, but better.** Every element must serve the task on this screen. If it is not needed every time, it opens on demand. |
| PRI-02 | **At most one primary action per screen.** Never more than one accent-filled button; a screen with no action of its own (settings, a workspace) has none. Everything else is secondary, a link or an icon. |
| PRI-03 | **The content is the screen.** The thing the person came for (a call, a document, a map) gets the space. Controls float over or beside it, small. |
| PRI-04 | **Calm by default.** No permanent rails, badges, banners or counters on the start screen or the main workspace. Use a dot, a chip or a toast. |
| PRI-05 | **Short on screen, detail on demand.** Labels are a few words. Explanations go in a tooltip, an info icon or the next step. |
| PRI-06 | **Good defaults over settings.** Changes apply straight away. Never add a Save button to settings. |
| PRI-07 | **Same thing, same look, everywhere.** Build from the parts in section 6. A new part needs a core or profile rule first. |
| PRI-08 | **Trust is visible but quiet.** Privacy, security and test states are always shown, as one icon or chip, never as a paragraph. |

Influences: Dieter Rams for function, Apple's interface rules for clarity, Samsung One UI for
phone execution.

---

## 2. Colour (TBD)

Two themes, **dark** and **light**, with the same token names. Names are semantic: screens
use the name, and the theme picks the value. An app's code maps them once (Veil:
`crates/veil-app/src/theme.rs`).

### Surfaces

| Token | Dark | Light | Use |
|---|---|---|---|
| `page` | `#17161C` | `#F4F4F7` | Screen background. |
| `surface` | `#222129` | `#FFFFFF` | Panels, sheets, dialogs, menus, action bars, grouped lists. |
| `inset` | `#292831` | `#EDECF2` | Content placeholders (empty media), list groups on a sheet, segmented tracks. |
| `raised` | `#2E2D37` | `#E8E7EE` | Inputs, secondary buttons, toasts, cards on a surface. |
| `raised-hover` | `#3A3945` | `#DCDBE4` | Hovered raised items. |
| `raised-pressed` | `#27262F` | `#D8D7E0` | Pressed raised items. |
| `line` | `#3D3B47` | `#D6D5DE` | 1 px borders and separators. Never a fill for content. |

### Text

| Token | Dark | Light | Use |
|---|---|---|---|
| `text` | `#F3F2F7` | `#1B1A21` | Titles, body, labels. |
| `muted` | `#A7A5B4` | `#5E5C6A` | Secondary text, values, section headings, idle icons. |
| `link` | `#A3A0F8` | `#4B46D6` | Text links, link icons, and small marks: ticks, unread dots, spinners (3:1 on every surface in both themes; `accent` is not, in dark). |
| `on-fill` | `#F3F2F7` | `#FFFFFF` | Text and glyphs on `accent`, `danger`, `overlay-label` and person colours. Switch knobs. |
| `danger-text` | `#F58A8C` | `#B01F23` | Red text and glyphs: error lines, danger links, a crossed microphone. |

### Meaning

| Token | Dark | Light | Means | Never use for |
|---|---|---|---|---|
| `accent` | `#5B57E0` | `#5853E0` | The one main action, selected state, switch on. *App may set (COL-05).* | Decoration, headings, second buttons, small marks (use `link`). |
| `accent-hover` | `#4A46C4` | `#4842C8` | Hovered accent: darker, so `on-fill` keeps 4.5:1. *App may set with `accent`.* | |
| `accent-pressed` | `#403CB0` | `#3B36B0` | Pressed accent. *App may set with `accent`.* | |
| `danger` | `#C02A2E` | `#C4262A` | Fill for the action that ends or removes. Text on it is `on-fill`. | Text and glyphs (use `danger-text`), warnings. |
| `danger-hover` | `#A82226` | `#A61F23` | Hovered danger: darker, so `on-fill` keeps 4.5:1. | |
| `danger-pressed` | `#921C20` | `#8E1A1E` | Pressed danger. | |
| `success` | `#4CC38A` | `#17714A` | Good, ready, secure, live activity. | Buttons. |
| `warn` | `#E8B34B` | `#8F5B00` | Look at this: test mode, degraded, waiting. | Errors. |

### Derived fills

| Token | Dark | Light | Use |
|---|---|---|---|
| `danger-tint` | `#4A2A30` | `#FBE4E5` | A toggle that is off and matters (glyph in `danger-text`). Hover mixes in 15 % `danger`, pressed 25 %; the glyph keeps 3:1. |
| `warn-tint` | `#3A3222` | `#FBEFD7` | Warning chip background (text in `warn`). |
| `person-1` to `person-5` | `#A83E6C` `#276AA0` `#4A7423` `#8A5A12` `#7A4FBF` | same as dark | Avatar fills, initials in `on-fill`. |
| `switch-off` | `#3D3B47` | `#8A8896` | Track of a switch that is off. The `on-fill` knob keeps 3:1 on it. |
| `scrim` | black 55 % | black 35 % | Behind dialogs and sheets. |
| `overlay-label` | black 70 % | black 70 % | Labels over media. Text and glyphs on it are `on-fill` only, a crossed microphone too. Dark enough for 4.5:1 over white media. |

### Colour rules

| ID | Rule |
|---|---|
| COL-01 | Must use tokens. Never write a colour value in a screen. |
| COL-02 | Never use colour alone to carry meaning. Pair it with an icon, shape or word. |
| COL-03 | At most one accent-filled button per screen (PRI-02). Accent text links do not count. |
| COL-04 | Red: it ends, removes or failed. Amber: look at this. Green: good. Nothing else uses them. |
| COL-05 | An app may set `accent`, `accent-hover` and `accent-pressed` only, one set per theme. All three must pass A11Y-03 with `on-fill` on them. Surfaces, text and meaning colours are shared. |
| COL-06 | Every app ships both themes. The default follows the system setting; Settings offers **System · Light · Dark** as a segmented control. |
| COL-07 | Never assume a theme. No colour baked into images, icons or logos: a one-colour logo or glyph takes `text`, so it flips with the theme. |
| COL-08 | Design and check every screen in both themes. A screen is not done until both pass the checklist. |
| COL-09 | Light theme: inputs and secondary buttons that sit on `surface` get a 1 px `line` border, since `raised` on white is faint. |

**Contrast.** Every body and small text pairing on `page`, `surface`, `inset` and `raised`
passes 4.5:1 in both themes, hover and pressed
states included, and
`danger-text` on `danger-tint` passes 3:1 for glyphs. UI shapes pass 3:1: `link` marks on
every surface, and a switch knob on its track in both states. A palette change must keep that:
check each pairing again. Only text of 24 px or more may use A11Y-03's 3:1 allowance (the heaviest core weight is
600, under the 700 that WCAG needs for 18.66 px large text).

---

## 3. Type

The system UI font (Segoe UI on Windows, SF on macOS and iOS, Roboto on Android, a system
sans on Linux). Never bundle a text font unless the platform has none. Weights: **400** and
**600** only.

| Role | Size / weight | Colour | Example |
|---|---|---|---|
| `title-page` | 30 / 600 | `text` | Settings |
| `title-screen` | 24 / 600 | `text` | New call |
| `title-panel` | 22 / 600 | `text` | People |
| `title-dialog` | 18 / 600 | `text` | Leave the call |
| `title-sheet` | 17 / 600 | `text` | Security (phone) |
| `title-bar` | 16 / 600 | `text` | Title in a workspace header |
| `body` | 15 / 400 | `text` | Rows, fields |
| `button` | 14 / 600 | `on-fill` or `text` | Copy invite link |
| `secondary` | 14 / 400 | `muted` | Device line, captions |
| `small` | 13 / 400 | `muted` | Hints, chips, media labels |
| `section` | 12 / 600, uppercase | `muted` | TODAY, IN THIS CALL · 5 |

| ID | Rule |
|---|---|
| TYP-01 | Use only these roles. A new size needs a new role in the core. |
| TYP-02 | One title per screen, panel or dialog. A line under it only to state status. |
| TYP-03 | Section headings are uppercase by style only. Write them in sentence case in code. |
| TYP-04 | Never centre more than two lines. Long text is left aligned, at most 70 characters wide. |
| TYP-05 | Changing numbers (timers, counts) use tabular figures where the font has them. |

---

## 4. Space, shape and size

### Spacing scale

`4 · 8 · 12 · 16 · 20 · 24 · 32 · 48 · 64`. Never use other values.

| Use | Value |
|---|---|
| Icon to label, items in a row | 8 |
| Between cards, paired buttons, grouped blocks | 12 |
| Inside panels and dialogs, phone screen edge | 16 to 24 |
| Between unrelated sections | 32 |
| Desktop screen edge | 24 minimum |

### Corners (restrained, continuous)

| Token | Radius | Shapes |
|---|---|---|
| `radius-xs` | 6 | Labels over media, highlighted list rows |
| `radius-sm` | 10 | Buttons, inputs, toasts, segmented controls, cards inside a sheet |
| `radius-md` | 12 | Media cards, side panels, dialogs, menus, list groups |
| `radius-lg` | 14 | Floating action bars |
| `radius-xl` | 16 | Phone bottom sheets (top corners) |
| `radius-full` | capsule | Chips, switches, grabbers, avatars, dots |

| ID | Rule |
|---|---|
| SHP-01 | Corners use continuous smoothing (0.6) where the renderer allows. |
| SHP-02 | Only chips, switches, grabbers, avatars and dots are capsules or circles. A button never is. |
| SHP-03 | No shadows on desktop. Separate layers by fill step (`page` → `surface` → `raised`) and a 1 px `line` on floating layers. |
| SHP-04 | No gradients, glass or blur. Flat fills only. |

### Sizes

| Item | Desktop | Phone |
|---|---|---|
| Primary button | 52 (screen), 48 (panel), 44 (dialog pair) | 52 |
| Compact button | 32 to 38 | 44 minimum |
| Icon button | 46 (action bar), 40 (screen corner), 32 to 36 (close, inline) | 48 (action bar), 44 minimum |
| Input | 44 to 52 | 52 |
| List row | 52 | 48 |
| Menu row | 38 | 48 |
| Start column | 320 wide, centred | screen width minus 32 |
| Side panel | 344 wide, 16 from the edges | bottom sheet |
| Dialog | 440 to 460 wide | bottom sheet or full screen |

| ID | Rule |
|---|---|
| SIZ-01 | Phone touch targets are 44 × 44 or larger. The hit area may exceed the drawn shape. |
| SIZ-02 | Reference frames: desktop 1280 × 800, phone 390 × 844. Layouts must still work at 1024 × 640 and 360 × 640. |

---

## 5. Layout patterns

Every screen is one of these. A profile names which of its screens uses which.

| ID | Pattern | Rule |
|---|---|---|
| LAY-01 | **Start** | One centred column: logo, identity, the primary action, one input or link, a short list (at most 3 items), a status chip at the bottom. Settings is a gear top right. Nothing else. |
| LAY-02 | **Page** | Back link top left (chevron + where it goes), large title, grouped lists. Used for settings and checks. |
| LAY-03 | **Workspace** | Quiet header top left (title, status icon, at most one chip), the content filling the screen, one floating action bar bottom centre. Corners stay empty. |
| LAY-04 | **Side panel** | Floats right of the content, 16 px margins, shrinks the content. One at a time. Title top left, close top right, main action pinned at the bottom. |
| LAY-05 | **Dialog** | Centred over a scrim. Close top left, title centred, buttons at the bottom. Only for a decision that blocks the task. |
| LAY-06 | **Phone** | Title at the top, actions at the bottom in thumb reach. Side panels and dialogs become bottom sheets: grabber, centred title, **Done** top right. |

| ID | Rule |
|---|---|
| LAY-07 | The most used thing is the largest and most central. |
| LAY-08 | Never add a screen if a sheet, menu or panel on the current one does the job. |
| LAY-09 | Empty space is fine. Never fill it with tips, promotions or stats. |

---

## 6. Components

Each part has one look in every app.

### Buttons

| Kind | Fill | Text | Use |
|---|---|---|---|
| Primary | `accent` | `on-fill`, 600 | The one main action. Optional leading glyph. |
| Secondary | `raised` | `text`, 600 | Cancel, second choices. |
| Danger | `danger` | `on-fill`, 600 | The one action that ends the session (Veil: Leave). At most one per screen. |
| Link | none | `link`, 400 | Low-weight actions: Options, Calendar. |
| Danger link | none | `danger-text`, 400 | Rare destructive actions: delete, replace a key. |
| Icon | `raised` | `text` or `muted` glyph | Toggles and tools. Must have a tooltip and a name. |

- BTN-01: In a pair, both buttons have the same width. The main one is on the **right**.
- BTN-02: A destructive choice in a dialog is a red link **below** the pair, never one of the pair.
- BTN-03: Toggle state shows in fill and glyph together (off = `danger-tint` + crossed glyph).
- BTN-04: Labels are verbs or verb phrases. Never "OK", "Yes" or "Submit".

### Action bar

The floating bar in a workspace (LAY-03).

- BAR-01: Sized by its buttons, centred, floating 20 px above the bottom edge. `surface`, `line` border, `radius-lg`, 8 px padding, 8 px gaps.
- BAR-02: Buttons in groups by purpose, groups split by a 1 px `line` divider. The session-ending action sits last, apart, as a danger button with a label.
- BAR-03: Status on a button is an 8 px dot (`link` unread, `warn` needs attention). Never a number badge. The state is also in the button's name and tooltip ("Chat, unread"), so colour never carries it alone (COL-02).
- BAR-04: At most 8 buttons. Never add one for a new feature: it goes in **More**.
- BAR-05: Phone: one row in thumb reach, 48 px buttons, the ending action last.

### Media card

For people, video, files or anything shown as a large card.

- `inset` fill, `radius-md`. A placeholder (avatar or icon) centred when there is no picture.
- Label bottom left on `overlay-label`, `small` type, `radius-xs`. A state glyph may lead it.
- Live state: a 2 px `success` ring. No other border.
- A grid fills the height to the bar. Odd last row centred.

### Inputs

- `raised`, `radius-sm`, 44 to 52 high, 16 px inner padding, placeholder in `muted`.
- An action that submits the input sits inside it on the right, so it needs no separate button.
- Errors: one line under the field in `danger-text`, saying what happened and what to do.

### Grouped list

- Rows in a `surface` group (`inset` on a sheet), `radius-md`, separators inset 20 px.
- Row: label left (`text`), value right (`muted`), one trailing control: chevron, switch or tick.
- Switches, never checkboxes. Segmented controls, never dropdowns, for 2 to 4 choices.
- Segmented: `inset` track; the chosen segment is `raised` in dark, `surface` with a `line` border in light.
- A `section` heading above each group.

### Menus

- `surface`, `radius-md`, `line` border, opened from the button that owns it.
- Rows: heading, tick row, value row with chevron, slider, switch, segmented, red row, separator.
- MEN-01: A menu changes things in place. Anything with more than one step opens a panel or dialog.

### Panels and sheets

- See LAY-04 and LAY-06. One job per panel.
- Lists expand per item on demand, so the list stays short.

### Toasts

- `raised`, `radius-sm`, `line` border, 44 high, centred near the bottom, above any bar.
- One line, at most one quiet action. Goes by itself after about 4 seconds.
- TST-01: For news that needs no decision. Never for an error that blocks.

### Chips and dots

- Status chip: `surface`, capsule, 36 high, dot + short text, chevron if it opens something.
- Warning chip: `warn-tint` fill, `warn` text, one word.
- Dots: 8 px. Never numbers or text in a dot.

### Avatars

- Circle, initials in `on-fill` 600 at 36 % of the diameter. The fill is one of `person-1` to
  `person-5`, picked by FNV-1a (32-bit) over the UTF-8 bytes of the person's ID, modulo 5, plus 1, so every
  app gives the same person the same colour in every call.
  Each gives `on-fill` 4.5:1 in both themes; a new person colour must too.
- Sizes: 112, 84, 64, 36.

### Progress

- A spinner and one line ending in `…`. Always offer Cancel or a way out.
- Long waits say what you are waiting for.

---

## 7. Icons

System icon font where there is one (Segoe Fluent Icons on Windows), otherwise one bundled
open-licence set (Veil uses a Phosphor subset). Sizes: 16 to 18 in buttons, 13 to 14 inline,
10 to 12 for chevrons.

| Meaning | Glyph | Meaning | Glyph |
|---|---|---|---|
| Opens more | chevron right | Back | chevron left |
| Close | × | More | … |
| Settings | gear | Copy | two sheets |
| Add | + | Edit | pencil |
| Secure | lock | Verified | shield |
| Info | i in a circle | Warning | triangle |
| People | people | Chat | speech bubble |

- ICO-01: One glyph per meaning in every app. A profile may add meanings, never reuse a glyph.
- ICO-02: Every icon-only button has a tooltip (desktop) and an accessible name.
- ICO-03: Never draw an icon or a logo by hand. Use the font glyph or the real asset.

---

## 8. Words

Plain UK English, sentence case, calm. Write like a person helping a friend.

| ID | Rule | Do | Don't |
|---|---|---|---|
| WRD-01 | Labels: 1 to 3 words. | Copy link | Click here to copy your link |
| WRD-02 | Buttons say what happens. | Save and close | OK |
| WRD-03 | Errors: what happened, then what to do. | This link has expired. Ask for a new one. | Error 410: token invalid |
| WRD-04 | No jargon on screen. Detail goes in a report or stats view. | Your firewall may block guests | Inbound UDP 49152 blocked |
| WRD-05 | No placeholders that teach syntax. | Paste an invite link | KEY@HOST:PORT |
| WRD-06 | No em dashes. Use a full stop, a comma, or ` · ` between facts. | Default · Internet + local | Default — Internet + local |
| WRD-07 | Never blame the person. Never "simply" or "just". | Couldn't reach the host | You entered a wrong link |
| WRD-08 | In-progress text ends with the `…` character. | Searching… | Searching... |
| WRD-09 | Say "you". Name people by name. | Alex is hosting | The host user |
| WRD-10 | Security wording is exact, never stronger than the truth. | Not verified | Secure |
| WRD-11 | Dates `dd/mm/yyyy`, times 24-hour. | 07/12/2026, 14:00 | 12/07/2026, 2pm |

---

## 9. States and motion

Every interactive part defines: **idle, hover, pressed, focus, disabled, loading, empty, error**.

| State | Rule |
|---|---|
| Hover | `raised` → `raised-hover`, `accent` → `accent-hover`, `danger` → `danger-hover`. No size change. |
| Pressed | `raised-pressed`, `accent-pressed`, `danger-pressed`, for the press only. |
| Focus | 2 px `link` ring outside the shape, for keyboard focus only. Never removed. |
| Disabled | Prefer hiding the action. If shown, say why in text beside it: a disabled control takes no hover or focus, so a tooltip on it never appears. If shown: `raised` fill and `muted` text for every kind, no hover or press. |
| Loading | Keep the layout. Swap the label for a spinner and `…` text. Never block the whole screen. |
| Empty | One quiet line and the next action. No illustrations. |
| Error | Inline, next to its cause, in `danger-text`. A full screen only when the task cannot go on. |

- STA-01: Every action shows feedback within 100 ms.
- STA-02: A screen that ends a session offers exactly two choices (go back in, go home).
- STA-03: While reconnecting, keep the content on screen, dimmed, with one status line.
- MOT-01: 150 to 200 ms, ease-out, for panels, sheets, menus and toasts. Never over 300 ms.
- MOT-02: Motion shows where something came from. Never decorative.
- MOT-03: Respect the system reduce-motion setting: fade instead of slide.

---

## 10. Accessibility

| ID | Rule |
|---|---|
| A11Y-01 | Everything works by keyboard. Tab order follows reading order. Escape closes the top layer. |
| A11Y-02 | Every control has an accessible name and role. Icon buttons use their tooltip text. |
| A11Y-03 | Contrast: 4.5:1 for body text, 3:1 for large text and UI shapes. |
| A11Y-04 | Never meaning by colour alone (COL-02). |
| A11Y-05 | Text scales to 200 % without clipping. Labels wrap; buttons grow. |
| A11Y-06 | Live changes are announced politely, not on every frame. |

---

## 11. Platforms

| ID | Rule |
|---|---|
| PLT-01 | Fonts and icons come from the system where it has them (sections 3 and 7). |
| PLT-02 | Shortcuts use Ctrl on Windows and Linux, Cmd on macOS. Show them in tooltips. |
| PLT-03 | Phones get the phone patterns (LAY-06, SIZ-01). Never shrink the desktop layout. |
| PLT-04 | A feature that needs a system permission works on every supported platform and offers an "Open settings" way out. |

---

## 12. Adopting this in an app

1. Copy `tokens.json` values (both themes) into your app's theme in one place. Map every name; add none.
2. Create `profiles/<app>.md` from the template below.
3. Map each screen to a layout pattern (section 5).
4. Build from section 6 parts. A part you need that is not here: propose it for the core if
   another app could use it, otherwise add it to your profile.
5. Draw desktop and phone before coding.
6. Run the checklist on every UI change.

**An app may set:** `accent`, `accent-hover` and `accent-pressed` (per theme), its logo, its action bar's buttons and
groups, extra glyph meanings, extra words for its domain.
**An app may not change:** surfaces, text and meaning colours, type roles, spacing, radii,
sizes, states, words rules, accessibility.

### Profile template

```markdown
# <App> profile

Core: docs/design/UI_GUIDELINES.md. This file adds; it never overrides.

## Values set
- accent: <token value or "core">
- Logo: <path to the real asset>

## Screens
| Screen | Pattern | Primary action |
|---|---|---|

## Action bar
Groups, in order. The ending action.

## Extra parts and rules
<APP>-01 ...

## Words
Domain terms and the words to use for them.

## Gaps
Where the app does not yet match the core.
```

### Review checklist

- [ ] No more than one accent button on the screen.
- [ ] No new permanent chrome on the start screen or the workspace.
- [ ] Only tokens, type roles, spacing values, radii and sizes from the core.
- [ ] Buttons are verbs; labels 1 to 3 words; no em dashes; no jargon.
- [ ] Errors say what happened and what to do, next to their cause.
- [ ] All states: idle, hover, pressed, focus, disabled, loading, empty, error.
- [ ] Keyboard path works; every icon button has a name and tooltip.
- [ ] Phone uses sheets and bottom actions; targets 44 px or more.
- [ ] Works at 1024 × 640, 360 × 640 and 200 % text.
- [ ] Checked in light and dark.
- [ ] Desktop and phone drawn before coding.
