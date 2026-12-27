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
   `logo.rs`, `mobile.rs`, `mobile/widgets.rs`, `mobile/sheet.rs`, `screens/dialog.rs`,
   `screens/call_menus.rs`, `screens/mod.rs`, `lib.rs`, `app.rs`, `app/`, `tests/ui.rs`,
   and `i18n/` but for your own file in `i18n/he/`. The old widgets stay until UI-01 closes, even when nothing calls them.
3. **A new file goes under a file you own**, as its submodule (`screens/share.rs` owns
   `screens/share/`). Then no list of modules changes.
4. **Never write a colour, a corner or a text size.** Name a token or a `Type`.
5. **Never write left or right.** Use the parts, `Lane`, `bar` and `column`. They follow the
   language, so Hebrew turns them round.
6. **Do not use `Align::Center` for a column.** Its words then start in the middle. Use `column`
   and the `centred` parts.
7. **Few words.** A label is one to three words. The explanation is the part's `hint`.
8. **Change the look, not the behaviour.** Keep every security state in view.
9. **Do not edit `CHANGELOG.md`**, `docs/HANDOFF.md` or the profile's Gaps. Put those lines in your
   report. The coordinator adds them once.

## Words and Hebrew

**The rule: give a part plain English, or `i18n::trf` or `i18n::plural` when a value goes in the
words, give a name that someone chose to `Row::named` or `text::name`, and never call `tr`.**

The part looks the words up, puts them in reading order, and gives the same words to the tooltip and
the screen reader. Words you paint yourself without a part still need `i18n::tr` and
`i18n::paint_visual_text`.

New words need a row of context, English and Hebrew, with a tab between them (the context is empty).
Put it in your own file and no other:

| Issue | File in `i18n/he/` | Issue | File in `i18n/he/` |
|---|---|---|---|
| #172 | `home.tsv` | #178 | `call.tsv` |
| #173 | `settings.tsv` | #179 | `panels.tsv` |
| #174 | `nearby.tsv` | #180 | `menus.tsv` |
| #175 | `calendar.tsv` | #181 | `sharing.tsv` |
| #176 | `prejoin.tsv` | #182 | `leaving.tsv` |
| #177 | `joining.tsv` | | |

Look in `he.tsv` first, because most words are there. If two flows add the same English, the Hebrew
must be the same: a test fails if two files disagree. Do not take a row out of `he.tsv`, even when you
stop using it.

`cargo test -p veil-app --lib i18n` fails when a word given to a part has no row. It reads literals and
named constants in the call itself. It cannot follow `let label = ..`, so also draw your screen in
Hebrew (`Bench::new(form, true)`) and check `parts::missed::take()`, as `screens/ended/tests.rs` does.

## The parts

`form(ui.ctx())` says `Form::Desktop` or `Form::Phone`. Every part reads it and picks its own size,
so one screen can serve both. In a test, `set_form(ctx, Form::Phone)` draws the phone's.

### Layout: `parts::layout`

| Signature | When |
|---|---|
| `form(&Context) -> Form`, `Form::pick(desktop, phone) -> f32`, `Form::target() -> f32` | A size that differs between the two. `target` is the least size of anything pressed: 32, or 44 on the phone |
| `rtl() -> bool` | Only when you paint by hand |
| `column(rtl) -> Layout`, `across(rtl) -> Layout` | A column or row from the reading edge |
| `bar(ui, height, add) -> R` | A full-width row, such as a header |
| `Lane::new(rect, pad)`, `.start(w)`, `.end(w)`, `.rest()` | Hands out space in a painted row from its two ends |
| `focus_ring(&Ui, &Response, rect, radius)`, `focus_ring_inside(..)` | The keyboard ring on something painted by hand (FOC-01) |

### Words: `parts::text`

| Signature | When |
|---|---|
| `heading(ui, text, Type) -> Response` | A title. Announced as a heading |
| `centred_heading(ui, text, Type)` | The title of a start screen |
| `label`, `muted` `(ui, text, Type)` | Reading text, and a quieter supporting line |
| `name(ui, name, Type)` | A name or a title someone chose, or a code. Never translated |
| `coloured(ui, text, Type, colour)` | Words with a meaning: `WARN`, `SPEAKING`, `DANGER_TEXT` |
| `centred(ui, text, Type, colour)` | A line in the middle of a column |
| `section(ui, text)` | The small heading above a group. Pass it in sentence case |
| `line`, `wrapped`, `paint`, `font` | Measuring and painting by hand, in reading order. These do not translate: give them `i18n::tr(..)` |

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
| `.place(Place)` `.selected(bool)` `.dot(Option<(Meaning, words)>)` `.hint(&str)` `.enabled(bool)` `.show(ui)` | `Place` is `Bar` 46, `Corner` 40 or `Inline` 32 (phone 48, 44, 44). The words of a dot are spoken with the name (VEIL-02) |

### Choices: `parts::switch`, `parts::field`

| Signature | When |
|---|---|
| `switch(ui, &mut bool, name) -> Response` | A switch on its own. In a list use `Row::switch` |
| `segmented(ui, name, &[&str], &mut usize) -> bool` | Two to four short options. True when it changed |
| `level(ui, name, &mut f32, max) -> Response` | A volume or a strength. 1 is normal |
| `Field::new(&mut String, name)` `.hint` `.error(Option<&str>)` `.submit(label, enabled)` `.secret(bool)` `.limit(usize)` `.show(ui) -> Entered { response, submitted }` | A line of input, with its button inside and its error below |

### Lists and menus: `parts::row`, `parts::menu`

| Signature | When |
|---|---|
| `group(ui, add) -> R` | Rows on the page |
| `inset_group(ui, add) -> R` | Rows in a panel, dialog or sheet |
| `menu::menu(&ui, &anchor, name, width, add) -> Option<R>` | The pop-up of a button. Width is `menu::WIDTH` 280 |
| `menu::heading(ui, label)`, `menu::separator(ui)` | Parts of a menu |
| `menu::back(ui, title, hint) -> Response` | The top of a menu's second page |
| `Row::new(label)` `.icon(Icon)` `.value(&str)` `.detail(&str)` `.hint(&str)` `.enabled(bool)` | A row, in a group or a menu. Finish it with one of `nav` to `fact` |
| `Row::named(name)` | The same row for a person, a device or a saved setup. The name is never translated |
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
| `page::start(ui, id, width, \|ui, Part\| ..)` | First run, Home, joining, and the screens after a call. `draw` runs for `Part::Body`, then `Part::Actions`, which the phone keeps at the bottom. Width is `page::COLUMN` 320 |
| `page::page(ui, id, title, back, width, add) -> bool` | Settings and Connection. Width is `page::PAGE_WIDTH` 600, or `page::WIDE` 960 for a page of columns. True when back was pressed |
| `page::columns(ui, share, \|ui, Half\| ..)` | Two columns in a wide desktop window, one after the other elsewhere. `draw` runs for `Half::First`, then `Half::Second`. `page::is_wide` says which it will be |
| `page::back_link(ui, to) -> Response` | The same arrow elsewhere |
| `page::side_panel(ui, id, title, close, add) -> bool` | People, Chat, Security, Audio, Video, Effects. False once closed. Draw it before the stage |
| `overlay::overlay(&ui, id, title, close, width, add) -> bool` | A dialog, or a sheet on the phone. False once closed. Width is `overlay::DIALOG` 440. Closing must mean that nothing happened |

New icons: `Settings`, `More`, `Calendar`, `Plus`, `Edit`, `Search`, `Clock`, `Warn`, `Qr`,
`Delete`, `Pin`, `FullScreen`.

### Example

`screens/ended.rs` is the proof: one function for desktop and phone, and its tests beside it. Its
`draw` takes only what it shows and returns what was pressed, so a test needs no app. Copy that shape.
`parts::testing::Bench` draws a frame with no window, in English or in Hebrew, and lists what a screen
reader finds. `named` takes the English name in both.

## Tokens

| For | Names |
|---|---|
| Surfaces, back to front | `PAGE`, `SURFACE`, `TILE`, `RAISED` (`_HOVER`, `_PRESSED`), `LINE`, `SCRIM`, `OVERLAY_LABEL` |
| Words | `TEXT`, `MUTED`, `LINK`, `DANGER_TEXT`, and `ON_FILL` on `ACCENT` and `DANGER` |
| Fills with a meaning | `ACCENT`, `DANGER` (each `_HOVER`, `_PRESSED`), `DANGER_TINT`, `WARN_TINT`, `SWITCH_OFF` |
| States | `SPEAKING`, `WARN` |
| Corners | `R_XS` 6, `R_SM` 10, `R_MD` 12, `R_LG` 14, `R_XL` 16 |
| Gaps | `S1` 4, `S2` 8, `S3` 12, `S4` 16, `S5` 20, `S6` 24, `S8` 32, `S12` 48, `S16` 64 |

`ACCENT` and `DANGER` are fills only. As words or thin marks they are too dim: use `LINK` and
`DANGER_TEXT`. A test holds the pairs that may be used, at 4.5:1 for words and 3:1 for marks. The
concept's older accent, link and red differ slightly from these values. The tokens win.

## Who owns which file

Paths are under `crates/veil-app/src/`. Frames are the files under `ui-concept/`: `start/`,
`incall/`, `panels/`, `calendar/` and `features/` for the desktop, and `mobile/` (M) and
`features-m/` (Fm) for the phone.

| Issue | Desktop frames | Phone frames | Files it owns |
|---|---|---|---|
| #172 Start and Home | `1 Home`, start 01 to 05, calendar 1 and 2, F12 | M01 to M07, Fm11 | `screens/home.rs`, `screens/home_setup.rs`, `mobile/home.rs` |
| #173 Settings and Connection | `6 Connection`, start 06 to 08, F11 | M08 to M11, Fm10 | `screens/connection.rs`, `screens/connection/`, `screens/home_tools.rs`, `diagnostics/review.rs`, `screens/settings.rs` |
| #174 Nearby | start 09 to 12 | M12 to M15 | `nearby.rs` |
| #175 Calendar | calendar 3 to 6 | M16 to M19, M21 | `calendar.rs`, `calendar/`, `screens/calendar.rs`, `screens/calendar/` |
| #176 Pre-join | `2 Pre-join`, start 13 to 16 | M20, M22 to M24 | `screens/prejoin.rs`, `screens/firewall_note.rs`, `mobile/prejoin.rs` |
| #177 Joining and invites | start 17 to 20, F08 to F10 | M25 to M28, Fm07 to Fm09 | `screens/joining.rs`, `screens/invite.rs`, `screens/host_status.rs`, `invite_qr.rs`, `mobile/waiting.rs`, `mobile/invite.rs` |
| #178 The call | `3 Call`, calendar 7, incall 04 and 10 to 12, F06, F07 | M29 to M31, M41, M46, M47, Fm06 | `screens/call.rs`, `screens/call_top.rs`, `screens/controls.rs`, `screens/bento.rs`, `screens/cover.rs`, `screens/speaker.rs`, `screens/stats.rs`, `widgets/tile.rs`, `layout.rs`, `layout/`, `lobby_reminder.rs`, `mobile/call.rs`, `mobile/call_bar.rs`, `mobile/focus.rs` |
| #179 Side panels | `4 People`, panels 1 to 4, incall 05 and 06, F01 to F05 | M32 to M36, M42, Fm01 to Fm05 | `screens/panels.rs`, `screens/chat_panel.rs`, `screens/security_panel.rs`, `screens/group_check.rs`, `screens/verify_ask.rs`, `screens/effects.rs`, `screens/swatches.rs`, `lobby_gate.rs`, `mobile/panel.rs`, `mobile/people.rs`, `mobile/effects.rs` |
| #180 Bar menus | panels 5, incall 01 to 03 | M37 to M40 | `screens/bar_menus.rs`, `screens/device_settings.rs`, `screens/person_menu.rs`, `mobile/more.rs` |
| #181 Sharing | incall 07 to 09 | M43 to M45 | `screens/share.rs`, `screens/share/`, `screens/share_bar.rs`, `screens/share_sound.rs`, `mobile/share.rs` |
| #182 Leaving | `7 Call ended`, incall 13 to 17 | M48 to M53 | `screens/ended.rs`, `screens/ended/`, `handover_ui.rs`, `mobile/leave.rs` |

`5 Security` is superseded by the panel (#179): skip it.

### Who owns which screen test

The tests in `tests/ui/` drive the real screens with no window: they find a control by its name, then
click or type. Each file has one owner, who changes it when a label or a place on the screen changes.

| Issue | Files in `tests/ui/` |
|---|---|
| #172 | `home.rs`, `phone_home.rs` |
| #173 | `settings.rs`, `connection.rs` |
| #174 | `nearby.rs` |
| #175 | `calendar.rs` |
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
  keeps its settings and calendar in a temporary folder. Never use the person's own folder.

### What was split to make this true

Code moved between files and no screen changed:

- `screens/controls.rs`: the menus went to `screens/bar_menus.rs` (#180), and the effects to
  `screens/effects.rs` (#179). The bar's buttons stayed (#178). Audio, Video and Effects are now side
  panels, and what they hold for a device is in `screens/device_settings.rs`, which pre-join shares.
- `screens/call.rs`: the lines said on the way in went to `screens/joining.rs` (#177).
- `screens/panels.rs`: how guests reach the host went to `screens/host_status.rs` (#177).
- `screens/home.rs`: the end screen went to `screens/ended.rs` (#182).
- `widgets.rs`: the media card went to `widgets/tile.rs` (#178).
- `mobile.rs`: `call.rs` (#178), `more.rs` (#180), `panel.rs` (#179), `leave.rs` (#182) and
  `invite.rs` (#177). It keeps only the helpers the phone screens share.
- `app.rs`: changing the language went to `app/language.rs` (frozen).
- `mobile/call_bar.rs`: the share sheet and the sound strip went to `mobile/share.rs` (#181).

### Where two flows meet

Keep the signature of a function another flow calls. These are the meeting points:

| Seam | Owner of the function | Caller |
|---|---|---|
| `bar_menus::audio`, `video`, `effects`, `more_in_call` | #180 | `controls.rs` (#178) |
| `device_settings::audio_panel`, `video_panel`, `effects::panel` | #180, #179 | `panels.rs` (#179) |
| `device_settings::microphones`, `speakers`, `cameras`, `effects::strip`, `effects::looks` | #180, #179 | `prejoin.rs` (#176) |
| `person_menu` | #180 | tiles (#178), People (#179) |
| `more::button`, `more::data_menu` | #180 | `mobile/call.rs` (#178), `mobile/prejoin.rs` (#176) |
| `call::flip` | #178 | `mobile/prejoin.rs` (#176) |
| `effects::MIRROR_HINT`, `effects::FRAMING_HINT` | #179 | `mobile/prejoin.rs` (#176), `mobile/more.rs` (#180) |
| `share::current`, `remember`, `strip` in `mobile/share.rs` | #181 | `mobile/call_bar.rs` (#178) |
| `joining::line` | #177 | `call.rs` (#178) |
| `host_status::host_status`, `invite::lifetime` | #177 | `panels.rs`, `mobile/people.rs` (#179) |
| `firewall_note::show` | #176 | `host_status.rs` (#177) |
| `handover_ui::*` | #182 | `call.rs` (#178), `panels.rs` (#179) |
| `lobby_gate::show` | #179 | `call.rs` (#178) |
| `settings::gear`, `settings::open` | #173 | `home.rs`, `mobile/home.rs` (#172) |
| `calendar::home_today`, `show_quick_join` | #175 | `home.rs` (#172) |
| `calendar::call_chip` | #175 | `call_top.rs` (#178) |
| `home::start`, `home::check_invite`, `HomeHelpState` | #172 | the calendar (#175), `home_tools.rs` (#173) |
| Nearby calls on Home | #174 | `home.rs`, `mobile/home.rs` (#172) |

Some frames need both sides. The first owner does the drawing and the coordinator joins them:

- **Settings** has a gear on Home and a page of its own already, on desktop and phone. #172 keeps the
  call to `settings::gear` in the corner and draws nothing else of Settings. #173 redraws the page,
  which still shows the old grid of tools on the desktop, and takes `home_tools.rs` apart. Back from
  Connection still goes to Home; #173 may take it to Settings.
- **Already used** is drawn in Home's error line (#172) with words that come from the engine. #177
  gives the words.
- **The pre-join from a meeting** (calendar 6, M21) is #176's screen with a title from #175.

### What the drawings show that Veil does not do

UI-01 changes looks, not behaviour. These are decided: leave them out, and do not wait for an answer.
Each is a follow-up after UI-01.

| Drawn | For now | Issue |
|---|---|---|
| Rejoin, Try again, and asking again after a call | One button, Back to home, and the report link | #182 |
| Connection with no Save button | Connection keeps Save and its "Unsaved changes" | #173 |
| The calendar and today's meetings on the phone (M02, M03, M16 to M19, M21, M31) | The calendar is desktop only, as #160 made it, and these issues cover the phone only where it has the screen already | #172, #175, #176, #178 |

### Still in English

The calendar came from #160 with no Hebrew. #175 adds it as it moves each screen to the parts. Some
reasons a call ends (`engine/guest.rs`) have none either; #182 adds them to `leaving.tsv`.
