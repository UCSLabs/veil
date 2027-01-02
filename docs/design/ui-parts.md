# Shared parts for the new design (UI-01)

What the redesigned screens are built from, and which files each redesign issue owns. Issue #171
made the parts; issues #172 to #182 use them, one flow each, at the same time.

The code is `crates/veil-app/src/parts/`. The values are `crates/veil-app/src/theme/tokens.rs`. The
drawings are in [`ui-concept/`](ui-concept/), and Veil's own rules in
[`profiles/veil.md`](profiles/veil.md). Rule IDs such as `PRI-02` are from the shared core
guidelines and that profile.

## Rules

1. **Own your files, and only those.** The [table](#who-owns-which-file) gives each file one owner.
   If you need a change in a file you do not own, report it to the coordinator. Do not make it.
2. **The shared files are frozen**: `parts/`, `theme.rs`, `theme/`, `widgets.rs`, `icons.rs`,
   `logo.rs`, `mobile.rs`, `screens/mod.rs`, `lib.rs`, `app.rs`, `tests/ui.rs`. The old widgets
   are gone: a screen that needs a control takes it from `parts/`.
3. **A new file goes under a file you own**, as its submodule (`screens/share.rs` owns
   `screens/share/`). Then no list of modules changes.
4. **Never write a colour, a corner or a text size.** Name a token or a `Type`.
5. **Never write left or right.** Use the parts, `Lane`, `bar` and `column`. They follow the
   reading direction of the `ui`, which Hebrew (#159) turns round.
6. **Do not use `Align::Center` for a column.** egui then forgets the direction. Use `column` and
   the `centred` parts.
7. **Few words.** A label is one to three words. The explanation is the part's `hint`.
8. **Change the look, not the behaviour.** Keep every security state in view.
9. Do not edit `CHANGELOG.md`, `docs/HANDOFF.md` or the profile's Gaps. Put those lines in your
   report. The coordinator adds them once.

## The parts

`form(ui.ctx())` says `Form::Desktop` or `Form::Phone`. Every part reads it and picks its own size,
so one screen can serve both. In a test, `set_form(ctx, Form::Phone)` draws the phone's.

### Layout: `parts::layout`

| Signature | When |
|---|---|
| `form(&Context) -> Form`, `Form::pick(desktop, phone) -> f32`, `Form::target() -> f32` | A size that differs between the two. `target` is the least size of anything pressed: 32, or 44 on the phone |
| `rtl(&Ui) -> bool` | Whenever you need the direction yourself: to paint by hand, or to pass to `column` and `across`. It is the language's direction, the same inside a corner that fills from the end |
| `column(rtl) -> Layout`, `across(rtl) -> Layout` | A column or row from the reading edge |
| `bar(ui, height, add) -> R` | A full-width row, such as a header |
| `Lane::new(&Ui, rect, pad)`, `.start(w)`, `.end(w)`, `.rest()` | Hands out space in a painted row from its two ends |
| `chosen_edge(&Painter, rect, radius)` | The edge round the chosen one of several, painted by hand (A11Y-03). It is measured against what is around the shape, not against its fill |
| `focus_ring(&Ui, &Response, rect, radius)`, `focus_ring_inside(..)` | The keyboard ring on something painted by hand (FOC-01) |

### Words: `parts::text`

| Signature | When |
|---|---|
| `heading(ui, text, Type) -> Response` | A title. Announced as a heading |
| `centred_heading(ui, text, Type)` | The title of a start screen |
| `label`, `muted` `(ui, text, Type)` | Reading text, and a quieter supporting line |
| `coloured(ui, text, Type, colour)` | Words with a meaning: `WARN`, `SPEAKING`, `DANGER_TEXT` |
| `centred(ui, text, Type, colour)` | A line in the middle of a column |
| `section(ui, text)` | The small heading above a group. Pass it in sentence case |
| `line`, `wrapped`, `paint`, `font` | Measuring and painting by hand. All painted words go through these |

`Type` is `Page` 30, `Screen` 24, `Panel` 22, `Dialog` 18, `Sheet` 17, `Bar` 16, `Body` 15,
`Button` 14 and `Section` 12, all semibold but `Body`; then `Secondary` 14 and `Small` 13, regular.

### Buttons: `parts::button`, `parts::icon_button`

| Signature | When |
|---|---|
| `Button::primary(label)` | The one main action of a screen (PRI-02) |
| `Button::secondary(label)` | Any other action |
| `Button::danger(label)` | Leave, or confirming something destructive |
| `.icon(Icon)` `.hint(&str)` `.enabled(bool)` `.width(f32)` `.wide()` `.centred()` `.size(Size)` `.show(ui) -> Response` | `Size` is `Screen` 52, `Panel` 48, `Dialog` 44 (the default) or `Compact` 36. The phone uses 52, and 44 for `Compact` |
| `pair(ui, other, main) -> (Response, Response)` | Two choices. The main one is at the end (BTN-01) |
| `link(ui, label)`, `centred_link(ui, label)` | A second choice, written as a link |
| `danger_link(ui, label)` | A destructive choice under a pair, such as End call for everyone. Ask again before it acts |
| `IconButton::new(Icon, name)` | An icon with its name as the tooltip |
| `IconButton::device(Icon, name, on)` | Microphone and camera. Off is crossed on the danger tint (VEIL-01) |
| `.place(Place)` `.selected(bool)` `.dot(Option<(Meaning, words)>)` `.hint(&str)` `.joined(bool)` `.show(ui)` | `Place` is `Bar` 46, `Corner` 40 or `Inline` 32 (phone 48, 44, 44). The words of a dot are spoken with the name (VEIL-02) |
| `icon_button::side(ctx, Place)`, `icon_button::joined_corners(ui, leading)` | For a control that is drawn by hand beside an `IconButton`: its size, and the corners of each half of a joined pair |
| `hint::on(response, text)` | The tooltip of anything drawn by hand. Use it in place of egui's `on_hover_text`, which the keyboard cannot open |

### Choices: `parts::switch`, `parts::slider`, `parts::field`

| Signature | When |
|---|---|
| `switch(ui, &mut bool, name) -> Response` | A switch on its own. In a list use `Row::switch` |
| `segmented(ui, name, &[&str], &mut usize) -> bool` | Two to four short options. True when it changed |
| `level(ui, name, &mut f32, max) -> Response` | A volume or a strength, as wide as its place. 1 is normal |
| `percent(f32) -> u16` | The whole percent to write beside a level. It is what a screen reader says |
| `Field::new(&mut String, name)` `.hint` `.error(Option<&str>)` `.submit(label, enabled)` `.submit_hint(&str)` `.secret(bool)` `.limit(usize)` `.show(ui) -> Entered { response, submitted }` | A line of input, with its button inside and its error below |

### Lists and menus: `parts::row`, `parts::menu`

| Signature | When |
|---|---|
| `group(ui, add) -> R` | Rows on the page |
| `inset_group(ui, add) -> R` | Rows in a panel, dialog or sheet |
| `menu::menu(&ui, &anchor, name, width, add) -> Option<R>` | The pop-up of a button. Width is `menu::WIDTH` 280 |
| `menu::heading(ui, label)`, `menu::separator(ui)` | Parts of a menu |
| `menu::frame() -> Frame` | The box of a pop-up that holds something other than rows, such as emoji |
| `Row::new(label)` `.icon(Icon)` `.value(&str)` `.detail(&str)` `.hint(&str)` `.enabled(bool)` | A row, in a group or a menu. Finish it with one of the next six |
| `.nav(ui)` | Opens more. An arrow at the end |
| `.action(ui)`, `.danger(ui)` | Acts at once |
| `.tick(ui, chosen)` | One of a list |
| `.switch(ui, &mut bool)` | A setting |
| `.fact(ui)` | Cannot be pressed |

A menu stays open on a press inside, so call `ui.close()` in a row that acts. Never open a second
pop-up from a menu: egui keeps only one.

### Telling: `parts::notice`, `parts::chip`, `parts::person`

| Signature | When |
|---|---|
| `notice::toast(&ui, id, message, Option<action>, above) -> bool` | Something that just happened. You decide how long. Never the only place for a security state |
| `notice::card(ui, Meaning, title, detail, add) -> R` | Something that stays until it is dealt with |
| `notice::error(ui, message)` | What is wrong, under the thing it is about |
| `chip::status(ui, label, Meaning, hint) -> Response` | A dot and a word that can be pressed, such as the connection setup |
| `chip::warning(ui, label, hint)` | The Demo chip (VEIL-08) |
| `chip::paint_dot(&ui, centre, Meaning)` | A dot. Say the same thing in the owner's name |
| `person::avatar(ui, diameter, name, id)`, `person::paint_avatar(..)` | Pass the person's ID as `id`, so two people with one name differ |

`Meaning` is `New`, `Good`, `Warn` or `Bad`.

### Places: `parts::page`, `parts::overlay`

| Signature | When |
|---|---|
| `page::start(ui, id, width, \|ui, Part\| ..)` | First run, Home, joining, and the screens after a call. `draw` runs once for `Part::Body` and once for `Part::Actions`. The phone keeps the actions at the bottom and draws them first, so neither part may rely on the other having run. Width is `page::COLUMN` 320 |
| `page::page(ui, id, title, back, width, add) -> bool` | Settings and Connection. Width is `page::PAGE_WIDTH` 600, or `page::WIDE` 960 for a page of columns. True when back was pressed |
| `page::columns(ui, share, \|ui, Half\| ..)` | Two columns in a wide desktop window, one after the other elsewhere. `draw` runs for `Half::First`, then `Half::Second`. `page::is_wide` says which it will be |
| `page::back_link(ui, to) -> Response` | The same arrow elsewhere |
| `page::side_panel(ui, id, title, close, enter, add) -> bool` | People, Chat, Security, Audio, Video, Effects. False once closed. `enter` moves the keyboard into it, for one opened by keyboard. Draw it before the stage |
| `overlay::overlay(&ui, id, title, close, width, add) -> bool` | A dialog, or a sheet on the phone. False once closed. Width is `overlay::DIALOG` 440. Closing must mean that nothing happened |
| `overlay::question(...) -> bool` | The same, but a press on the dimmed page does nothing. Only for a question that opens by itself and where closing is an answer: the relay question, where closing leaves the call |

New icons: `Settings`, `More`, `Calendar`, `Plus`, `Edit`, `Search`, `Clock`, `Warn`, `Qr`,
`Delete`, `Pin`, `FullScreen`.

### Example

`screens/ended.rs` is the proof: one function for desktop and phone, and its tests beside it. Its
`draw` takes only what it shows and returns what was pressed, so a test needs no app. Copy that shape.
`parts::testing::Bench` draws a frame with no window and lists what a screen reader finds.

## Tokens

| For | Names |
|---|---|
| Surfaces, back to front | `PAGE`, `SURFACE`, `TILE`, `RAISED` (`_HOVER`, `_PRESSED`), `LINE`, `SCRIM`, `OVERLAY_LABEL` |
| Words | `TEXT`, `MUTED`, `LINK`, `DANGER_TEXT`, and `ON_FILL` on `ACCENT` and `DANGER` |
| Fills with a meaning | `ACCENT`, `DANGER`, `DANGER_TINT` (each `_HOVER`, `_PRESSED`), `WARN_TINT`, `SWITCH_OFF` |
| People | `PEOPLE`, through `person_colour(id)`. `person::avatar` does this for you |
| States | `SPEAKING`, `WARN` |
| Corners | `R_XS` 6, `R_SM` 10, `R_MD` 12, `R_LG` 14, `R_XL` 16 |
| Gaps | `S1` 4, `S2` 8, `S3` 12, `S4` 16, `S5` 20, `S6` 24, `S8` 32, `S12` 48 |

`ACCENT` and `DANGER` are fills only. As words or thin marks they are too dim: use `LINK` and
`DANGER_TEXT`. A test holds the pairs that may be used, at 4.5:1 for words and 3:1 for marks. The
concept's older accent, link and red differ slightly from these values. The tokens win.

## Who owns which file

Paths are under `crates/veil-app/src/`. Frames are the files under `ui-concept/`: `start/`,
`incall/`, `panels/`, `calendar/` and `features/` for the desktop, and `mobile/` (M) and
`features-m/` (Fm) for the phone.

| Issue | Desktop frames | Phone frames | Files it owns |
|---|---|---|---|
| #172 Start and Home | `1 Home`, start 01 to 05, calendar 1 and 2, F12 | M01 to M07, Fm11 | `screens/home.rs`, `screens/home/`, `screens/home_setup.rs`, `mobile/home.rs` |
| #173 Settings and Connection | `6 Connection`, start 06 to 08, F11 | M08 to M11, Fm10 | `screens/connection.rs`, `screens/connection/`, `screens/home_tools.rs`, `diagnostics/review.rs`, `diagnostics/review/`, `screens/settings.rs` |
| #174 Nearby | start 09 to 12 | M12 to M15 | `nearby.rs`, `nearby/` |
| #175 Calendar | calendar 3 to 6 | M16 to M19, M21 | The files #160 adds. None on `main` yet |
| #176 Pre-join | `2 Pre-join`, start 13 to 16 | M20, M22 to M24 | `screens/prejoin.rs`, `screens/prejoin/`, `screens/firewall_note.rs`, `mobile/prejoin.rs`, `mobile/prejoin/` |
| #177 Joining and invites | start 17 to 20, F08 to F10 | M25 to M28, Fm07 to Fm09 | `screens/joining.rs`, `screens/joining/`, `screens/invite.rs`, `screens/invite/`, `screens/host_status.rs`, `invite_qr.rs`, `mobile/waiting.rs`, `mobile/invite.rs` |
| #178 The call | `3 Call`, calendar 7, incall 04 and 10 to 12, F06, F07 | M29 to M31, M41, M46, M47, Fm06 | `screens/call.rs`, `screens/call/`, `screens/call_top.rs`, `screens/controls.rs`, `screens/bento.rs`, `screens/cover.rs`, `screens/speaker.rs`, `screens/stats.rs`, `widgets/tile.rs`, `layout.rs`, `layout/`, `lobby_reminder.rs`, `mobile/call.rs`, `mobile/call_bar.rs`, `mobile/focus.rs` |
| #179 Side panels | `4 People`, panels 1 to 4, incall 05 and 06, F01 to F05 | M32 to M36, M42, Fm01 to Fm05 | `screens/panels.rs`, `screens/panels/`, `screens/chat_panel.rs`, `screens/chat_panel/`, `screens/security_panel.rs`, `screens/security_panel/`, `screens/group_check.rs`, `screens/verify_ask.rs`, `screens/effects.rs`, `screens/swatches.rs`, `lobby_gate.rs`, `mobile/panel.rs`, `mobile/people.rs`, `mobile/effects.rs` |
| #180 Bar menus | panels 5, incall 01 to 03 | M37 to M40 | `screens/bar_menus.rs`, `screens/device_settings.rs`, `screens/person_menu.rs`, `mobile/more.rs` |
| #181 Sharing | incall 07 to 09 | M43 to M45 | `screens/share.rs`, `screens/share/`, `screens/share_bar.rs`, `screens/share_bar/`, `screens/share_sound.rs`, `screens/share_sound/`, `mobile/share.rs`, `mobile/share/` |
| #182 Leaving | `7 Call ended`, incall 13 to 17 | M48 to M53 | `screens/ended.rs`, `screens/ended/`, `handover_ui.rs`, `handover_ui/`, `mobile/leave.rs`, `mobile/leave/` |

`5 Security` is superseded by the panel (#179): skip it.

### Who owns which screen test

The tests in `tests/ui/` drive the real screens with no window: they find a control by its name, then
click or type. Each file has one owner, who changes it when a label or a place on the screen changes.

| Issue | Files in `tests/ui/` |
|---|---|
| #172 | `home.rs`, `phone_home.rs` |
| #173 | `settings.rs`, `connection.rs` |
| #174 | `nearby.rs` |
| #176 | `prejoin.rs`, `phone_prejoin.rs` |
| #177 | `invite.rs` (the waits, the invite and how guests reach a host, on both forms) |
| #178 | `call.rs` |
| #179 | `people.rs`, `phone_people.rs`, `chat.rs`, `security.rs`, `effects.rs` |
| #180 | `call_menus.rs`, `phone_menus.rs` |
| #181 | `sharing.rs` |
| #182 | `leaving.rs` (leaving, handing over and the screen after a call, on both forms) |

`tests/ui.rs` holds the page they all draw on and is frozen. A new test goes in your file, or in a
submodule of it, so `tests/ui.rs` does not change.

- Update the name or the way to a control, and keep what the test proves. Do not loosen a check to
  make it pass.
- A test may pass through another flow's screen: the tests of Connection start at Home's gear. If your
  change breaks a file you do not own, report it to the coordinator.
- Open the app with `Page::desktop()` or `Page::phone()`. They keep nothing. `Page::desktop_in(&Folder)`
  keeps its settings in a temporary folder. Never use the person's own folder.

### What was split to make this true

The first branch (#171) moved code between files and changed no screen:

- `screens/controls.rs`: the menus went to `screens/bar_menus.rs` (#180), and the effects to
  `screens/effects.rs` (#179). The bar's buttons stayed (#178). Audio, Video and Effects are now side
  panels, and what they hold for a device is in `screens/device_settings.rs`, which pre-join shares.
- `screens/call.rs`: the lines said on the way in went to `screens/joining.rs` (#177).
- `screens/panels.rs`: how guests reach the host went to `screens/host_status.rs` (#177).
- `screens/home.rs`: the end screen went to `screens/ended.rs` (#182).
- `widgets.rs`: the media card went to `widgets/tile.rs` (#178).
- `mobile.rs`: `call.rs` (#178), `more.rs` (#180), `panel.rs` (#179), `leave.rs` (#182) and
  `invite.rs` (#177). It keeps only the helpers the phone screens share.
- `mobile/call_bar.rs`: the share sheet and the sound strip went to `mobile/share.rs` (#181).

### Where two flows meet

Keep the signature of a function another flow calls. These are the meeting points:

| Seam | Owner of the function | Caller |
|---|---|---|
| `bar_menus::audio`, `video`, `effects`, `more_in_call` | #180 | `controls.rs` (#178) |
| `device_settings::*` | #180 | `panels.rs` (#179), `prejoin.rs` (#176) |
| `effects::panel`, `strip`, `looks` | #179 | `panels.rs` (#179), `prejoin.rs` (#176) |
| `person_menu` | #180 | tiles (#178), People (#179) |
| `more::button` | #180 | `mobile/call_bar.rs` (#178) |
| `bar_menus::mirror`, `data_use`, `data_use_choices`, `saving_line` | #180 | `screens/prejoin/options.rs`, `mobile/prejoin.rs` (#176) |
| `call::flip` | #178 | `mobile/prejoin.rs` (#176) |
| `effects::MIRROR_HINT`, `effects::framing` | #179 | `screens/prejoin/options.rs` (#176), `screens/bar_menus.rs`, `mobile/more.rs` (#180) |
| `share::current`, `remember`, `strip` in `mobile/share.rs` | #181 | `mobile/call_bar.rs` (#178) |
| `joining::line` | #177 | `call.rs` (#178) |
| `host_status::host_status`, `invite::lifetime` | #177 | `panels.rs`, `mobile/people.rs` (#179) |
| `firewall_note::show`, with the state, the profile and a `Place` | #176 | `host_status.rs` (#177) |
| `handover_ui::*` | #182 | `call.rs` (#178), `panels.rs` (#179) |
| `lobby_gate::show` | #179 | `call.rs` (#178) |
| `settings::gear`, `settings::open` | #173 | `home.rs`, `mobile/home.rs` (#172) |
| `home::start` | #172 | `home_tools.rs` (#173) |
| Nearby calls on Home | #174 | `home.rs`, `mobile/home.rs` (#172) |

Some frames need both sides. The first owner does the drawing and the coordinator joins them:

- **Settings** has a gear on Home and a page of its own, on desktop and phone (#173). #172 keeps the
  call to `settings::gear` in the corner and draws nothing else of Settings.
- **Already used** is drawn in Home's error line (#172) with words that come from the engine. #177
  gives the words.
- **The pre-join from a meeting** (calendar 6, M21) is #176's screen with a title from #175.

### What the drawings show that Veil does not do

These are new behaviour. Do not add them under UI-01 without a decision:

- Rejoin, Try again and asking again on the screens after a call (#182). Veil has one button there,
  Back to home, and the report link.
- Asking about the router port before the first hosted call (#176).
- Connection without a Save button (#173).
- Meetings on Home and in the call, until #160 lands (#172, #178).
