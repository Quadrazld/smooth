# Working on this fork of Smooth: read before changing anything

Smooth is a Windows 11 taskbar replacement in Rust: a bar of glass "islands", each of which can open a panel. This is a fork with many
features of its own. Most bad changes here had one cause: **something was built anew that already existed**, so it looked, moved or was
configured differently from everything around it.

Where this file and `CONTRIBUTING.md` disagree, this file wins. `docs/DESIGN.md` has the reasons; read the section of what you touch, not all of it.
Names below are symbols: `grep` for them, line numbers move.

## This file is binding

The user demands it of every agent: **do exactly what is written here, nothing on your own authority.** These are orders, not advice; "only a test" is no excuse.
If a rule is in the way, or something not covered could touch the user's programs, accounts, music, lights or files: **stop and ask.** Only the user lifts a rule, for that one time.
If you broke one, say so at once.

**★ Golden rules:** everything in the sections marked ★, as the first agent wrote it (`git show 918835c:AGENTS.md`), and every line ending in ★, which the user made golden. Never delete, shorten or reword them.
Lines ending in "(later)" were added afterwards and may be tidied. If a new rule or wish conflicts with a golden one, **ask the user whether to change it**; until they say so, the golden rule holds.

## ★ 0. The way to work

1. **Find the nearest thing that exists** (table in 2) and read its whole path: config, state, input, view, settings, render. Copy its structure.
2. **"Like X" means X's code**, not something that resembles it. If X's mechanism is too narrow, widen it so both use it. Never write a second one.
3. Write the logic in `core` with a test, then the view.
4. **Look at it**: render to a PNG and open the picture (section 6). "It compiles" says nothing about looks.
5. Go through the checklist (section 7). Report plainly what you did not or could not check. Movement cannot be seen in a render: say so.

Do obvious details without asking (hover, tooltip, right-click menu, haptics on the phone page, symmetry). Ask **before** building when something is
a real choice, seems illogical, or has a security or privacy cost. The user speaks Turkish: answer in short, plain Turkish, without code names.

## ★ 1. Mistakes that were made. Do not repeat them

| What went wrong | Why | Instead |
|---|---|---|
| A download button that was asymmetric | Drawn by hand with guessed offsets | `ui.icon_button` / `ui.button` in a square rect centred with `r.center(w, h)`; compare the gaps left and right in the render |
| "Swipe like the music island" became a fast, buggy slide of its own | Own animation, own thresholds, reacting to every pointer event | The belt: `queue::Peek` + `views::key` + `views::peeks` + `Surface::pass` (section 4) |
| A new island appeared on both screens and could not be removed from one | Per-screen settings were not known, `cfg.bar.order` was used | `order_for(screen)` and `put(screen, ..)`, never `order` directly (section 3) |
| An island that comes by itself had no way to be switched off | Added to the layout outside the settings | `Island::visits()` and `Own::without` (section 3) |
| Two topics shared one bit, so two features redrew each other | A bit was picked without looking | All 32 bits of `views::topic` are taken. Reuse a fitting topic, or widen the type everywhere |
| Notifications made Windows write gigabytes to the disk | A costly call in a loop, which itself caused the next change | Look at the cheap mark first (`core::looks::Looks`, `Asks`); run `scripts/measure.ps1` after touching notifications, polling or files |
| Files were read every second although everything was paused | Only "is there anything" was asked, not "does anything move" | Look often only while something moves, and at folders only after a cheap mark has changed (`core::looks::Looks`) (later) |
| The whole phone page shrank for a moment | One class name for the page and a small picture | Look for a class in all of `kumanda.css` before using it again (later) |
| The phone page was cut off at the bottom | Screen height corrected twice | Measure at 393x852 with standalone mode; bottom 46 px hold nothing that can be pressed |
| A feature worked but nobody could find it | No settings entry, no line in the changelog | Section 7 |

## ★ 2. What already exists. Reuse it

| You need | Use | Where |
|---|---|---|
| Icon button, text button (Primary/Normal/Quiet) | `icon_button`, `button` | `shell/src/ui.rs` |
| Switch, thick slider, one of several, text field, card, empty state | `toggle`, `slider`, `segments`, `field`, `card`, `empty` | `shell/src/ui.rs` |
| Any other thing to press | `spot`, then set `.alt` (right click), `.tip`, `.detail`, `.role` | `shell/src/ui.rs` |
| Icons | constants in `ui::g` (Segoe glyphs). Never emoji or drawn paths if a glyph exists | `shell/src/ui.rs` |
| Colours | `ui.c` (`Palette`): `text dim faint card track well raised glow line accent on_accent good warn bad`. No literal colours in views; light mode exists | `shapes/src/color.rs` |
| Content of an island | `Flow`: `add`, `gap`, `text`, `sized`, `icon`. The same code measures and paints (`ui` is `None` while measuring) | `shell/src/views/bar.rs` |
| Width that does not twitch with changing figures | `f.sized(text, widest_text, ..)` or a fixed measured width | `views/bar.rs` |
| An island that fills as something goes on | `fill(ui, area, radius, part)` as in `downloads` | `views/bar.rs` |
| Figures in the middle of a round spot | `ui::number`; `center` leaves them a little too low | `shell/src/ui.rs` (later) |
| Two or more islands in one place | `State::sides`, `face` and `fetch_host`, as downloads and questions behind the clock; the island in front gives the width | `shell/src/state.rs` (later) |
| Panel of an island | `What::Widget(Island::X)`: size and painting | `views/widgets.rs` |
| A length chosen by turning | `Act::Drum` with `core::drum`, as in the panel of the clock | `views/home.rs` (later) |
| Wheel over something that turns one at a time | `self.notches.turn(.., motion.belt())`: never two at once | `shell/src/input.rs` (later) |
| Opening of a panel | It grows out of its island by itself: `panel_owner`; as wide as the island, at least `widgets::least` | `shell/src/overlay.rs` (later) |
| Right-click menus | `Menu`, with "Bu ekranda gösterme" already on every island | `views/menu.rs` |
| Rows of the settings | `l.section`, `l.toggle`, `l.pick(.., picks!(..))`, `l.choose`, `l.button`, `l.note` | `views/settings.rs` |
| Springs and durations | `cx.motion.*`; they know the user's speed and reduced motion. No own durations | `motion/src/lib.rs` |
| Something later or once | `self.after(Tick::X, ms)`, `later`, `cancel`. No sleeping threads, no frame loops | `shell/src/app.rs` |
| Work off the interface thread | `jobs.rs` with `link.post(Msg::..)` | `shell/src/jobs.rs` |
| Secrets | DPAPI: `platform/src/seal.rs`, `vault.rs`; damaged/busy files: `store::read_kept` | |
| Reading a file or answer of unknown size | bounded `os::util::read` | `platform/src/util.rs` |

Model islands to copy from: **Timer** (comes by itself, buttons, panel), **Downloads** (swipe between items, fill, several sources),
**Lights** / **ShowDesktop** (vertical drag as a dial), **Discord** (pull up/down for a window), **Gpu** (small meter with a choice in the settings).

Measures: islands are `H` = 40 high, the pill `PILL_H` = 46, `GAP` and `MARGIN` 8. Two-line islands: title 13/600 at `y+4` (18 high), below it 10.5/400
`dim` at `y+21` (14 high). Buttons in an island: 28x28, glyph 15, `dim`. Outer gap about 8. Radii: half the height for islands and round buttons,
16 for cards, 12 for segments. What belongs together stands closer than what does not.

## ★ 3. Islands and screens

- Which islands a screen has is kept **per monitor**: `Bar.screens` (`Own { order, left, right, without }`), by the monitor's name. `Bar.order` and `Bar.other`
  are only what older settings had.
- Read with `cfg.bar.order_for(screen)` and `cfg.bar.seat(screen, i)`; change with `cfg.bar.put(screen, i, Seated::..)`, `arrange`. `st.screen_of(monitor)` gives the `Screen`.
- `st.shows(i)`: is it in the order of any bar. It does **not** count islands that came by themselves; `cfg.bar.visits(screen, i)` tells about those.
- **A new island is off by default**: do not add it to the default `order`, do not insert it into anyone's screens. The user adds it per screen in Ayarlar > Adalar.
- Only something temporary may come by itself, and only if the user asked for that. Then: `Island::visits()`, and the guest list in `layout::islands`.
  It must be removable on each screen alone, and stay away afterwards (`without`; `put` does this).
- Do not show the same thing twice. Example: batteries beside the clock hide the battery island on that screen (`batteries_beside`).
- Without content an island has width 0 and must be in the `retain` list of `layout::islands`.

### Adding an island, all places

1. `core/src/config.rs`: `islands!(..)`. Settings of its own get `#[serde(default)]` behaviour and must read old files; one of several is `choice!`.
2. `views/bar.rs`: its drawing function and arm in `island`, name and click in the function with `Act::Toggle(What::Widget(i))`.
3. `views/mod.rs`: `topics` (what makes it paint again), `key` if its content can pass from one to another, `title`.
4. `views/widgets.rs`: the panel, if it has one. `layout.rs`: `retain` if it can be empty.
5. `views/settings.rs`: group, `island_name`, `island_sub`, `of_island` (right click > Ayarlar), search words of the page.
6. `render.rs`: a view for every state (`x`, `x-done`, `x-widget`).
7. Data is only fetched while the island or its panel is on some screen.

## ★ 4. Swiping and dragging

The user's reference for feel is the **music pill**. It has: a pull opens a drum of all there is to choose (`State::reel`; where there are only two, one pull = one step), a threshold, an end, reversal in mid-way, a spring that can be
interrupted. To give that to another island:

1. State: a `queue::Peek` in `State`. On grab `begin()`, on moves `pull(up, back, on)`, for the wheel `turn(by)`. It returns true only when the step changes; only then set `dirty`.
2. Input: a variant of `Grab` in `input.rs`, taken from `Grab::Press` once past the threshold (`ISLAND_DRAG` 9, `APP_DRAG`) and along the right axis; on taking it: `hide_tip`,
   `squeeze(.., false)`, `feel(.., None)`. Finish both on release and where a grab is lost. A click must still be a click.
3. Page: the step has to be in `views::key`, and `views::peeks` / `turned` has to give the direction. Then `Surface::pass` moves old and new page on one belt.
   Without this you get a fade or a jump, not a swipe.
4. Wheel: gather small deltas (`self.turned`) and act on whole steps, one at a time. Fine wheels send dozens of events.
5. Keep one width for all items that can be turned to, so the island does not change size while it moves.
6. Look out for what the island already does with a drag (taking a file out, moving the island after holding, `HOLD`).
7. The belt follows the hand, and the nearer page counts on release: `Peek::begin(reach, still)`, `pull`, `end`, then `App::belts`; `views::lag` names the island. (later)

Wheel on the pill and the status is volume (Ctrl: only the song). Do not take gestures that are in use.

## ★ 5. Rules that always hold

- **Crates:** `core` decides and is tested, no Windows in it. `platform` only wraps Windows. `shell` ties together. `unsafe` only in `platform`, `compose` and the few window files of `shell`.
- **Nothing runs when nothing happens.** A feature that is off has no thread, no socket, no timer. Poll only what is on screen, and rarely.
- **No new crates**, no change to `Cargo.toml`/`Cargo.lock` (feature flags of `windows` are fine; the version only at a release).
- New texts of the interface: plain Turkish strings, **no `tr()`**. Existing `tr()` stays. Comments and docs in English in the prose style around them; `CHANGELOG.md` in Turkish.
- Every list, cache and network answer has an upper limit. Broken data means "nothing there", never a crash.
- Lists in `State` go into `State::within_limits`. (later)
- Do not touch the rules around `--restore` and `--try`. The taskbar must come back after a kill at any moment.
- **Music island and pill:** the user's favourite. Do not change how it looks or cover the words of a song unless asked to.
- **Security:** nothing to the internet without the user knowing; keys, codes and tokens never in config, log, tooltip, error text or a reply; no user text to a shell; the remote only in the
  home network, encrypted, off by default, for music, lights, sleep and shutdown only, dead while the PC is locked. Tell the user of any new risk, in plain words, before building it.
- Discord: only the official local interface. Aeri: only its local address and the files already read. Phone Link's database is not read. Devices are only read, never written to. A sleeping mouse is not woken.
- The updater only knows this fork (`release::REPO`), never the original project.
- **This repository is public.** No names, addresses, home paths, room, bank or payment details in code, tests, texts or commits.

## ★ 6. Building and looking

The user runs Smooth from this checkout while you work, so its `.exe` is locked, and other agents may be editing too.

- Run `git status` first. Changes that are not yours stay as they are: no stash, reset, checkout or `git add -A`. Do not work on files another session is changing.
- Build elsewhere: `cargo build -p smooth-shell --profile fast --target-dir target/lyrics-dene2` (or `-dene3`; not the one that runs: `Get-Process smooth | select Path`). Do not make more target folders, each takes gigabytes.
- Before handing over: `cargo fmt --all`, `cargo clippy --workspace --all-targets --target-dir target/lyrics-clippy -- -D warnings`, `cargo test --workspace --target-dir target/lyrics`.
- Picture without touching the screen (bash): `SMOOTH_TEST=1 SMOOTH_HOME=<empty folder> target/lyrics-dene2/fast/smooth.exe --render <view> out.png [light] [scale=1.5]`. Views are the arms in `render.rs`. Look at dark, `light` and 1.5.
- `--render <view> out.png spots` lights every place that can be pressed and names those that overlap; run it after adding a button. (later)
- A live copy of your own needs its own `SMOOTH_HOME` and `SMOOTH_TEST=1`, and still sees the real players, volume and lights: do not press or turn those. Stop only what you started.
- **Never send clicks, keys or drags to the user's running Smooth** (one joined a Discord channel). Looking at the screen is allowed; the rest the user tries. (later)
- The `computer-use` screenshot minimises every window it was not granted, Smooth's bars too, and the user is left without a taskbar: do not use it. (later)
- Never kill the user's Smooth. A trial start is `smooth.exe --quit` on the running one, then the new build; tell the user that and when you did it.
  Start the new build from the app's Terminal panel (`run_in_terminal`), never from your own shell: Windows does not see what that writes to the registry (the night light fails). (later)
- After changes to polling, files or notifications: `scripts/measure.ps1`. A notification that arrives meanwhile makes Windows write about 18 MB by itself; measure again when it is quiet.
- Python is installed: run it with `py`. Plain `python` is only the shortcut to the Microsoft Store and says that there is none. ★

What the user's words mean: "kapat ve dene" = trial start as above. "commitle" = local commit. "commit + push" = no install. "commit + kur" = commit, push, install, no release.
"kur ve yayınla" = all of it with a release. Without such words: none of these. Never install what the user has not tried.
"hepsini yap" = "kur ve yayınla". Order: commit, build here with the new version number (`--release`), install that with `--install`, and only then push the tag. Never download the release to install it. ★
When a step is built and checked, make the trial start at once without being asked, say what to try, and only then ask how to go on (commit, install, fix). The user wants this every time; it allows the trial start only. (later)

## ★ 7. Checklist before you say it is done

- [ ] Uses the existing helpers and mechanisms; no second version of anything.
- [ ] Rendered and looked at: symmetric, centred, same sizes and gaps as its neighbours, dark and light, long Turkish text not cut.
- [ ] Every state: empty, one, many, loading, failed, paused, done.
- [ ] Two screens: can be on one and not on the other; switching it off on one leaves the other alone. One screen works too.
- [ ] Off by default, has a setting with a plain Turkish name and explanation, found by the search of the settings.
- [ ] Click, right click, tooltip, wheel; a drag does not count as a click; reduced motion works.
- [ ] Old `config.toml` still loads. Logic has a test; a repaired bug has a test that failed before.
- [ ] Costs nothing while off or out of sight.
- [ ] A line in the newest section of `CHANGELOG.md`, for users, in plain Turkish. `docs/DESIGN.md` if there is a reason worth knowing.
- [ ] If you made a mistake that another agent could repeat, or a new part others should reuse: add it to section 1 or 2 here, in one line.
- [ ] This file is read in every session, so keep it short: add only what another agent would surely get wrong or build twice, in one short line, and drop what no longer matters, but never a golden rule. Tell the user every addition to an md file in a few words, however small. (later)
