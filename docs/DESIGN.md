# How Smooth works

This is the map: what the parts are, which rules hold them together, and the reasons that cannot be read from the code.

## Rules

1. **The taskbar can always be brought back.** Everything that touches it is written so that the program may die on the next line.
2. **Nothing runs when nothing happens.** The program sleeps in `GetMessageW`. There are no frames, no polling for things that can
   announce themselves, and what must be polled (processor load, for example) is polled only while it is on screen.
3. **What moves is moved by the compositor.** The program says where things should end up; Windows' own compositor gets them
   there, on its own thread and at the refresh rate of each screen. A busy program does not make a movement stutter.
4. **What can be decided without Windows is decided in `core`** and has tests.
5. **No guest code in other programs.** No injection, no hooks inside other processes, no changed system files.

## Crates

```
motion   springs; no dependencies            ┐
shapes   colours, palettes, rectangles       ├ MIT or Apache-2.0, usable on their own
compose  glass, text, small moving parts     ┘
core     settings, dates, search, parsers, which button belongs to which window
platform windows, keys, sound, media, network, notifications, taskbar, tray
shell    state, views, input, and the loop that ties them together
```

`compose` knows nothing about the shell, `platform` draws nothing, and `core` has no Windows in it.

## One screen

Each monitor has a pair of windows covering all of it:

- the **showing** window has no redirection bitmap, holds the tree of visuals and lets every click through;
- the **input** window is invisible and has a region cut to the islands and panels, so clicks elsewhere reach whatever is below.

One pair per screen, however many islands there are, is what makes a pill able to grow into a panel without any window being
resized. With *Floating panels* enabled, the same pair draws the panel separately and leaves the islands in place.
Neither window ever takes part in Alt+Tab, Win+Tab or “show desktop”.

Above the painted content come live window pictures from the window manager (`compose/thumbs.rs`).

## Glass

A `Glass` is a backdrop, a tint, a rim, a shadow and content. All of them are tied by expressions to **five numbers in one property
set**: x, y, width, height, corner radius. The springs run on those numbers. The parts cannot drift apart while the shape
changes, because none of them has a size of its own.

Three backdrops: *live* (blurred windows behind, from the host backdrop brush), *wallpaper* (a blurred picture painted once, the
cheapest that still looks like glass) and *solid* (also used when Windows is told to show no transparency).

The live backdrop shows what is behind the *window*, never the glass below in the same window. So a menu, which opens over panels, has a second
blur between backdrop and tint that takes care of those (`Glass::over`).

## Movement

`motion` describes springs by angular frequency and damping, and keeps an exact model of each one that runs. When a movement is
interrupted, the model supplies the position and the velocity at that moment and the next spring starts from there. This avoids asking
the compositor, whose answer would be a frame old.

Measured, because the documentation says otherwise: what the Windows spring animation calls `Period` is `1/ω`, not the time of one
oscillation.

Three things move on layers of their own, so that they never have to know about each other:

- An island sits in a *carrier* (`compose/play.rs`) that takes it over the edge of the screen and back. All islands set out from the pointer: the delay grows
  with the distance to it, and what is close starts smaller and is damped less, so it swings further. That is why the bar looks fullest where the
  pointer is. A carrier that is called back halfway turns around where it is.
- An app icon is two visuals. The outer one glides along the bar and grows under the pointer, by an expression; the inner one is squashed by a click
  and hops.
- Apps that are left out by the arrow go into the mark of Start and come out of it (`Page::sprites`, `few`). One that is opened or closed stays where it stands: only what is put away has a place to go to.
- One song in the pill follows another as if they lay side by side on a belt (`Surface::pass`). The belt has one spring, so turning again before it rests goes on from there.
- Pulled aside and held for half a second, the player winds the song (`song::Wind`). Only what is shown moves meanwhile; the player is told once, on letting go.
- The bars leap within a frame and fall like something thrown (`Dance` in `platform/audio.rs`), 60 times a second. What goes on evenly stays at two thirds, so that a beat has room above it.
- The bars of the wave wear the two colours of the cover (`color::colors`; shades if there is one hue, greys if there is none, and deeper ones if it is dark), two bars in the main one for every bar in the other. These pass from bar to bar in steps that come with the levels, so they rest when the music does, and with reduced motion.
- Behind what the pill says of a song it fills with the main colour of the cover as the song goes on. It is drawn again only when that is a step more (`song::next_step`),
  at most once a second, and not at all while the pill cannot be seen or the song is stopped.
- The island of Discord is pulled like that too (`Grab::Logo`, `discord::Logo`): up brings its window to the front, or starts it if it is only in the notification area, down
  minimises it. Its logo comes out of the ground in the island or goes under, and then the room is back. The picture is the one of the installed app. What was popped out of
  Discord is left where it is (`discord::whole`).
- The pill does the same while a browser plays (`State::logo_web`): up goes to the tab, down minimises the window it is in. That is the one whose title has the song
  (`tasks::playing_window`), or its tabs are looked through on another thread. What a browser plays next nobody knows, so there is nothing to peek at.
- A click on an app shows its window or, if that is the one in use, minimises it (`tasks::click`). That is about the windows on the screen of that bar; those on another
  only count if it has none. The others are in its preview.
- The highlight of a button is squeezed, and a round light clipped to the button spreads from the click. It is thrown away afterwards.

To put a moving value somewhere *at once*, start an animation of a millisecond (`glass::put`). Stopping the old one and setting the value looks right
and is wrong now and then: the compositor skips a value it believes to be there already, and does not know where an animation has left it.
For the same reason a spring from a value to the same value is not started at all.

If Windows is set to show no animations, values jump and only short fades remain.

## Painting

A view is a function `fn(&mut Ui)`. It draws itself and, in the same pass, records what it is made of: clickable spots with their action and
accessible name, and things that must move (progress, wave, caret, running text). The record is then used for hit
testing, keyboard focus, hover frames and screen readers. There is no tree of widgets that could disagree with the picture.

Everything that changes has a topic (a bit). A message sets bits, and a surface repaints if it cares about one of them. Long lists are
painted in strips, only near what is visible.

Direct2D draws into composition surfaces. The device is WARP, Windows' software rasteriser: the pictures are small and
rarely change, and on the computer this was written on the driver of a hardware device alone took the program from 31 to 110 MB. The blur, the springs and the blending are done by
the compositor on the graphics card either way. The device can be lost at any time, so everything on it can be rebuilt.

Icons are taken straight from the files they are in. The usual way, `IShellItemImageFactory`, leaves every icon it has touched in a list of the shell's, at
256×256 and for as long as the process lives, which made 48 MB for some 230 apps.
A program with no icon in its file is asked for the one its window shows.

## The loop

```
wait → window procedures write events into a queue → events and messages from
threads change the state and set topics → repaint what cares → publish names
for screen readers → wait
```

A window procedure only writes down what happened. Nothing re-enters the program halfway through a change, which is what makes one
mutable `App` possible without locks.

Four things learned the hard way:

- wait in `GetMessageW` with a timer, not in `MsgWaitForMultipleObjects`: the compositor sends out changes from inside `GetMessageW`;
- `GetMessageW` handles *sent* messages without returning, so an event written down there is followed by a posted one;
- the dispatcher queue controller must live as long as its thread;
- do not touch the compositor in a tick that changes nothing, because every touch makes it draw a frame.

Slow work (files, network, icons, sound, media) lives on other threads and answers with messages.

## Keys

The low-level keyboard hook has a thread to itself and only runs a small state machine (`platform/keys.rs`, tested key by key). If the hook did
not return within the time Windows allows, it would be removed without notice, so nothing else may happen there. The machine also compares
its idea of the held keys with the real one, since key releases disappear behind the lock screen and administrator prompts. And a release always
goes where its press went: if Windows saw Ctrl go down and not come up, it would stay down for every program.

Windows opens its own Start when Win is released and no other key came in between, so a key without a meaning is slipped in. While some games
run, even minimised, Windows takes no keys from other programs. That is tried out at every press of Win. If it fails, Windows never hears
that Win is down, and what it would have done with Win+E and the like is done by the shell (`Key::Native`). In a game only Win on its own and Alt+Tab
are taken, everything else stays with Windows.

Not everything that changes the volume is a key. A gesture on the touchpad goes straight to Explorer, which shows its bubble. When that window
appears and the volume changes at the same moment, the window is hidden and the pill speaks instead (`core/bubble.rs`). One without the other is
somebody else's business: a program that sets the volume by itself, or the brightness, which has the same window.

## Pictures in memory

Icons and small pictures are kept by name in a `Cache` (`core/cache.rs`): at most 400, and 24 MB of pixels. What was not looked at for the longest time goes first, but never the icons
on the bar or in the tray. The limit is larger than what any panel shows at once, or loading would never end. Five seconds after the last panel has closed, large pictures (of the clipboard, of
wallpapers) shrink to 1 MB. The words of songs are kept for the one that plays only; the others are on the disk. `docs/OLCUM.md` says how to measure.

## Handing on the keyboard

Start needs the keyboard, so its window is the one in front when something is launched from it. Windows lets a program we start take over from there,
but takes that right back at the next key, and the release of Enter is one. A browser that is running already never had it. The new window would then
lie on top without the keyboard. So whoever starts something says so (`App::expect`), and the first window that is new, or that flashes because it may
not come forward, is brought to the front by us. If the keyboard has moved on in the meantime, nothing happens. If no window comes, the keyboard
goes back to where it was before Start.

## What was copied

`core/stash.rs` keeps the list, `shell/clips.rs` does everything with it. Pictures are saved the way they were copied, each in a folder
of its own, so that the file can have a name that says something wherever it is dragged to. The folder is named after the
picture, so the same one is never there twice. There is room for 60 pictures and 150 other things; what is kept for good does not count.

Pasting is a short wait rather than an action. The thing goes on the clipboard, the window from before gets the keyboard back, and Ctrl+V is only
pressed once that window has had it for a moment and *every key is up*. An Enter still held down would repeat in the other window, and in a chat that
sends the message. If the window does not come, or runs as administrator, it stays with copying, and the pill says so.

The list and its pictures are sealed on the disk (`platform/vault.rs`, DPAPI, for this account of Windows). Another program can only read a picture that was
handed to it, so `lend` opens that one first, and it stays open. What looks like a key or a password (`core/secrets.rs`) is not kept.

A picture counts as a screenshot if it comes from a program that takes them, or right after the keys for one. It then flies from
the pointer to its place in the pill. While the editor of the Snipping Tool is in front, each stroke copies the picture again;
only the last version is worth keeping, so it replaces the one before.

Windows runs a drag in a loop of its own until the button is let go. That loop has a thread for itself (`shell/take.rs`), which borrows the state of the
mouse from ours, or the bar would stand still for as long. Only copying is offered, so no program can take the file out of the list.
The picture on the pointer is ours: Windows draws one only over programs that ask for it, and none on the way there. It leans back from the way it
goes, and a screenshot that nobody took flies back into the pill.

## Taskbar

1. `hide` writes the current state of the taskbar to `taskbar.txt`, then sets it to hide itself and hides its windows. While the file
   exists there is something to put back.
2. The guard process waits for the main one to end, for whatever reason, and puts it back. It is started by an intermediate process that ends at once,
   so it does not belong to the process tree of the main one and “End process tree” does not reach it.
   If Explorer is down at that moment, the guard keeps trying for ten minutes.
3. If both die, the next start (or `smooth --restore`) finds the file.
4. If Explorer restarts, it broadcasts `TaskbarCreated`. The new taskbar is hidden again.

Whoever asks Explorer for something waits for its answer. That is what the thread `taskbar` is for: the interface only ever leaves a
request there and goes on, even if Explorer never answers. On the way out it waits two seconds, and leaves the rest to the guard.

The bar reserves its strip as an ordinary app bar, so maximised windows end above it. A bar that hides by itself reserves nothing.
When our tray host forwards an app bar message to Explorer, it re-allocates the shared `APPBARDATA` block for Explorer's process and
copies Explorer's updated rectangle back, so in-process, elevated, and third-party app bars work without spawning helper processes.

Explorer is told to let its taskbar hide itself only while it does not (`aside`). With two screens that wake one after the other there are for a moment two taskbars on one edge, and Explorer says in a box that a toolbar is already hidden there. It can do so without us too, so that box is closed (`close_clash`): only Explorer's, only with these words, only while the taskbar is hidden by us.

## Hiding

What a screen shows of the bar is one of four things (`Side` in `shell/overlay.rs`): all of it, only the pill, only a panel in the middle
of the screen, or nothing. A pure function decides, from whether the bar is unwanted there (a full-screen window, the setting, a window that
reaches it), whether the pointer called it back, whether something of it is open, and whether the pill has something to say.

- The islands are one row in the middle of the screen, and others can sit at its edges. If those at an edge need the place, the row steps aside
  just so far (`layout::seated`). Any island can be dragged, the pill too unless it shows something that is not its own. While it shows a song, pulling it at once turns to the next one or the one before (`Grab::Swipe`, `song::Turn`); to move it, it is held for a moment first. The player in its panel can be pulled too. One dropped among those at an edge
  belongs to that edge from then on, and one dropped among those in the middle to the middle (`Bar::carry`).
- The clock can be an island of its own (`clock`), the date below the time. On a bar that has it, the status leaves its own clock out.
- A pill that comes out alone takes the middle itself, and slides to its place in the row
  if the rest of the bar follows.
- Each screen has islands of its own, in `[bar.screens.G27Q2]`, by the name of the monitor: `order`, and `left` and `right` for those of them that sit at its edges.
  With more than one screen each gets its entry as soon as it is seen (`Bar::adopt`), from what it shows then: the main one `bar.order`, the others `bar.other`. So
  the one that is left when the main one is unplugged keeps its own. Entries of monitors that are not connected stay as they are. Two of the same model are told
  apart by where they are plugged in. The last island of the main screen cannot be switched off, and a panel whose island is not on the bar floats.
- The numbers are only what the settings show, the same as in the settings of Windows: the place among the active paths of `QueryDisplayConfig`. The name
  `DISPLAY2` can belong to another.
- What goes online is listed under *Gizlilik* in the settings (`core/traffic.rs`). Every request goes through `platform/web.rs` and has to say what it is for
  (`Why`), so a new one cannot be left out. The times and hosts there are those of the requests that were made, not of a plan. They are kept in memory only, and
  of an address only the host, as the rest can be a key.
- With nothing to show, the window is hidden too, so the system can hand the screen to a video or a game directly.
- The input window keeps a thread of two pixels along the edge. Touching it lights up the place at once, and 30 ms later the bar comes out
  from there. It leaves once the pointer is 80 units away.
- What is full screen has the edge to itself, without the thread. A video has buttons down there, and in many games the pointer wanders about
  unseen while the mouse turns the view.
- The space between an island and the edge belongs to the island. The pointer that called the bar is right there, so it already points at something,
  and the edge is easy to hit.
- To notice windows that come close, Smooth listens to the end of every move, and to changes of place only from the thread of the window in
  front: listened to globally, they are reported for everything that moves, the pointer included. A look every two seconds catches the rest.

## Clock and music

The panel with the timer, the stash, the notifications and the calendar opens out of the clock: the island of its own if there is one on that screen, else the one in the status island. The pill opens the music, which has a panel of its own.
The others stay where they are when a panel opens and step aside only as far as it needs (`grow` in `core/layout.rs`).
The panel of every other island opens out of it in the same way (`panel_owner` in `shell/overlay.rs`), as wide as the island itself, but never narrower than `widgets::least`. Only the apps that did not fit have a panel above their arrow.

The arrow at the end of the apps leaves out the pinned ones without a window (`bar.only_open`). It is there only if there is such a one.

## Going to what plays

The picture in the pill is a place of its own (`Act::Player`); the rest of the pill opens the panel of the music. A click while that window is in front puts it away, as on an app in the bar; the name of the place in the Discord island does the same. It brings the player to the front with the same matching as the card in Home, and never
starts one: an app without a window is only opened again if its program runs. If nobody knows whose the music is, the picture is a part of the pill like any other. With more than one program that plays something, a small button at the end of the pill turns to the next one, as the one in Home does. In a browser the tab
is looked up by the title of what plays, in what the browser tells screen readers (`platform/tabs.rs`), on a thread of its own and only on that click. Two that fit, or none: then only the window comes.

## What apps put into their menu

A right-click on an app also shows what the app itself offers there, such as a new private window or the last games: its tasks first, then its
categories in its own order, at most 8 lines each and only as many as the screen has room for. The lines of Smooth stay below them.

Windows keeps this in `%APPDATA%\Microsoft\Windows\Recent\CustomDestinations`, one file per app. Neither the name (a CRC-64 of the app's id) nor the format
is documented. `core/jumplist.rs` reads both as they were found on a real computer and drops everything from the first byte on that looks different.
Each line is a whole shortcut, which `platform/jumplist.rs` lets Windows take apart. Nothing is watched: the file is looked at when the menu opens, and
read again only if its time or size has changed. The menu waits for that at most 150 ms (about 20 the first time, 1 after that), because one that
grows under the pointer is worse; if it takes longer, it opens as it was before.

A line starts exactly the target and the arguments in its shortcut with `ShellExecute`, never through `cmd` or a command line put together from text.
A line whose program is gone is not shown.

A line has the picture its app gave it. Steam and Windows Terminal put their own logo on most of theirs; `Entry::face` knows a better one from what such a line
starts: the logo of the game, which Steam keeps on this computer, the icon of the shell, or one of Smooth's signs.

Documents an app had open are a setting of their own (`bar.menu_recent`), off because their names are nobody else's business. They come from
`IApplicationDocumentLists`, the interface Windows has for them, and only if the app asks for them in its file or has no file. While the setting is off, lines about files
and folders are also left out of the categories an app fills itself, as Office does. Titles of web pages in the lists of a browser are not files and do show.

Lines of your own go into `config.toml`. `app` is the id of the app, its name or its program, `run` a program or a link; `args` may be left out:

```toml
[[actions]]
app = "brave.exe"
label = "Gizli pencere"
run = "brave.exe"
args = "--incognito"
```

## The settings

The pages stand in groups (`GROUPS` in `views/settings.rs`), and a test sees to it that no page and no island is left out. The parts of a page are closed until somebody opens them, and stay as they were left (`folds.json`). Looking for something runs through the rows of all pages and leaves out those without the words, so what is found is the setting itself and not a link to it.

How to set things up is told in text files (`core/guides.rs`). They are part of the program and are written to `talimatlar` in the data folder when it starts, only if they differ.

The settings and the welcome are windows, though they are drawn as panels: only the user closes them, with the button or Esc. Starting a program, pointing at a window
or a window that comes to the front does not (`make_way` in `app.rs`; everything else that belongs to the bar goes with `close`). A panel opened while they are there takes their place in
`Shown::panel`, and they wait in `Shown::under`: next to it if there is room for both, out of sight otherwise, and back as soon as it closes. A game closes them, and something full screen in front of the settings closes those; the welcome waits, since it is only shown once.

They are dragged by their top. `State::sheet_by` says how far they are from the middle and is forgotten when the program ends; `layout::settle` in `core` keeps them on their screen
and off the bar. While they are dragged only the two numbers of the glass change: nothing is painted, and the region that takes clicks follows when they are let go. A double click puts them back.

## Moving windows

A preview dragged out of the bar becomes a card of its own (`Overlay::haul`). It follows the pointer without a spring, on every
screen it touches, so between two screens each shows its part. The outline is where the window will go; no outline means that
letting go changes nothing: over the bar, over the place the preview came from, or on the same screen for a maximised window.

`wins::landing` works that out from the window as it is now, and `wins::move_to` does it. An ordinary window keeps its size,
corrected for the scale of the other screen, and its invisible edges do not count. A maximised one has to be restored first:
Windows keeps it on its screen otherwise. Everything is posted, never sent, so a program that hangs cannot take the bar with it.

A window that is maximised on one screen may have its ordinary place on another, and that is where Windows opens it again once it was minimised. So `Lister` remembers the screen
each was last seen on, and `wins::activate_on` moves the ordinary place there first.

The live picture is moved, not registered again, or it would blink with every step of the mouse.

## Notification-area icons

Programs send their icons to the window of class `Shell_TrayWnd`. Smooth has one of the same name in front of Explorer's, reads each request, and
passes it on unchanged, so Explorer stays up to date and takes over without a gap when Smooth ends. The layout of those requests is
not documented by Microsoft; the notes of the [ManagedShell](https://github.com/cairoshell/ManagedShell) project (Apache-2.0) were the source.
The parser accepts any bytes without panicking.

## Limits and faces

Plan limits are read, never asked for. `core/usage.rs` turns each source into the same accounts: the files T3 Code refreshes in
`~/.t3/caches` (only the limits; the rest of those files is left alone), the sessions Codex writes down, what Claude Code hands to its status
line, the history the Claude app keeps of its percentages (without when they start over; that is taken from another reading if one knows), and files or addresses in a format of our own. The same account from two sources is one account, with the newer numbers. An
account T3 Code has not refreshed for a day longer than the others is a leftover and is not shown. Numbers, bars and rings say what is left, unless the settings ask for what is used.

The agents of T3 Code come from its database, `userdata/statev2.sqlite`. It is opened read-only and only for the length of one query (3 ms on a
database of 1.2 GB), because T3 Code replaces the file when it tidies up, and only after its write-ahead log has changed. The query asks for
titles and states, never for messages. `core/agents.rs` decides what they mean, by the rules T3 Code applies itself. A database this does not
understand is the same as none.

Windows gives other programs the words of a notification but not its picture. That is in the original text, which Windows keeps in
`wpndatabase.db`; it is opened read-only, with the SQLite that comes with Windows, and only when there is a new notification. That there is one shows in the size and
the time of that file and its write-ahead log: asking Windows for the list takes several calls into another process for every notification in it, which with
50 of them was all the work an idle Smooth did (`core/looks.rs`). If reading ever stops working, the icon of the app
is shown instead.

The same text can say where a click leads. An address that anybody can open is opened; what only the sender understands is not guessed at, and the app
comes forward instead. A message never puts a window away, as a click on the icon does.

## Words of songs

What is playing comes from Windows, whichever program plays it. `core/song.rs` makes a song of it, without “(Official Video)” and “- Topic”, and
`core/lyrics.rs` asks Unison first, as its TTML mostly has the times of single words, then LRCLIB, which has more songs but only lines (LRC). The recording whose
length is closest counts, up to eight seconds away: so far the lines of recordings with the same name nearly always came at the same time when we compared them.
Further off only the words are taken, without their times. Spotify hangs things on the title, such as the film a song is from, so it is looked for without them as well,
unless they make it another recording. Each song has a file, also if nobody has its words; that is asked again after three days, or at once when `Kept::WAY` has gone up.

Of words in Greek, Cyrillic or Korean letters we also show how they sound, written the way Turkish is (`core/roman.rs`): the pill, which has one line, shows that alone, and the panel has it below the line as it is written. It is found by rules, on this computer, after the words were read, so that what is kept stays as it was. Every character says what it gives, and with that the times of the words go along. Russian needs to know where a word is stressed to tell an o from an a; that is known for the words that are sung most. Where the letters do not say how they sound (Japanese, Chinese, Arabic, Hebrew, Thai) there is nothing, unless Aeri has it (`Line::said`).

Apple Music writes “Artist — Album” where the artist belongs; `song::guesses_from` leaves the album out.

It is off from the start, because somebody else learns what is playing. Nothing is asked before the song has played for a moment, and only while the words
can be seen: in the home panel, or in the pill. The clock is not polled either. The position Windows told is carried on, and there is one timer, for the moment the next line begins;
paused or out of sight there is none.

If it may show words the pill has the same width for every song, with words or without. A line too long for one row takes two, the second in place of the name of the song; what does not fit there either
comes in a second part, at a moment guessed from the letters, as nobody says when single words are sung.

The pill lights a line up as it is sung, the way Aeri does it (GPL like Smooth, and it has it from the browser extension Better Lyrics): the line is there a little
before its time, faint; each letter becomes bright, rises, comes down again and has some light around it for a moment (`wave` in `core/lyrics.rs`, `Verse` in
`compose/parts.rs`). At this size Aeri's own rise would be less than a pixel, so here it is higher. A row is painted once and every letter is a window onto its own
part of that picture, cut at whole pixels. The compositor gets the whole line at once and moves it alone. Only when the song is stopped, or goes on elsewhere, is it done
again. Dark letters have no light around them; with the calm style they do not rise; without animations in Windows the line is simply there.

The times of single words come from Aeri: it keeps what it found for each video in `%APPDATA%\ytm-rs\data\lyrics_cache`, and tells which video it plays. While it is the
player, and only if “Aeri” is on, that one file is read (`core/gzip.rs`, `read_aeri`), never written, and nobody else has to be asked. The delay set by hand
does not apply to these words. If they are not there after some twenty seconds, and with all other players, those of
Unison are used. Where nobody has more than the times of the lines, the words share the time of theirs by length, at most 0.13 s for a letter (`guessed`); that is a guess, and may be
off where a word is held.

All browsers count as one player, and Windows does not say whether a video is a song. So outside Aeri only what lasts up to fifteen minutes is asked about. Spotify
may leave the length out, and shortens it a second after the song has begun, by some seconds; words that were found by the first length stay.

Aeri tells Windows that it is at 0:00 when it begins to load a song, and nothing after that. Carried on from there, the words were about one and a half seconds ahead of what Aeri says itself in the one song that was measured. So it is with Aeri
alone, and different each time; whoever sets a delay by hand sets it for the lines of that song.

The panel of the music has all the words, in a list with a bar at its side. The line that is sung lights up letter by letter like in the pill, but is never bigger, so that no other line moves; for that we break all lines
into rows ourselves (`verses`). The list begins at its upper end. Once the line that is sung has come down to the middle it stays there, and the list moves until its end is there; the last lines go on down to it. There is no empty room at the ends but for a line and a half below the last one, which would fade at the edge otherwise.
The panel is dragged higher by the end that is away from the bar (`home.words`), or goes from one end of that to the other with a click. It is never lower than seven lines. The list
goes along with the song (`Out.follow`), but not within five seconds of somebody scrolling it. A click on a line with a time goes there, by way of Windows, if the player
lets it; the delay set by hand is counted in. The bar belongs to the list and not to the state, so a drag only moves layers (`Grab::Bar`, `Body::pull`).

A pin in that panel keeps it (`Shown.pinned`, `Slot::Pinned`). It then leaves the pill and floats right above it, so the pill still has room for notifications and the volume, and it does not count as an open panel: windows of apps still show
when pointed at, and it has no keyboard. It makes room for a panel that needs its place and for what is full screen, and comes back. The pin or a click on the pill closes it. It is not remembered when Smooth ends.
Pinned, it can be pulled sideways by its end, and its pill goes along (`State::away`, `tow` in `core/layout.rs`): the others step aside or into the place it has left, and the order in the settings stays as it was. Without the pin both slide back, and only then does the panel close.

Pulled up or down, the pill becomes a drum (`State::reel`, `Drum::line`, the same as for the length of a timer) with the songs to come and those before. It follows the hand, runs on when it is thrown and rests on one of them, which the pill then shows for a moment while the song goes on. Steps along the way were tried first, and then songs that snap into place: with both one had to aim. Outputs and downloads are turned in the same way; only where there are two sides, as the clock and the downloads behind it, every pull is one step (`Peek` in `core/queue.rs`). What comes next only Aeri tells: Windows knows nothing but the song that plays. Those before are the last two Smooth has seen the player play (`Heard`), in memory only. With Aeri the wave is a button meanwhile and plays the song that is looked at.

A game covers one screen. On the others the pill goes on, with its words and bars.

## The volume of the player

The player in the home panel has the volume of the program that plays, not of the computer. `media_session` in `core/tasks.rs` finds that program among those in the
volume mixer: by the name the player gives Windows, by its window, by its shortcut. If two would do, if two apps run in one program, or if it is a host
such as WebView2, there is no slider; the wrong program must not go quiet. Browsers have one volume for all their pages, and the row says so.
The wheel over the player and the pill turns the computer, with Ctrl the program. The mixer is read only while the panel is open, or for a moment after Ctrl and the wheel.

## Aeri

Aeri can let a Stream Deck speak to it, over a web socket at port 26540 of this computer. If the setting is on, Smooth does the same (`core/aeri.rs`, `platform/aeri.rs`), and
asks for a few things only: to like a song or not, its own volume, shuffle and repeat, and to play a song of its queue, at once or after this one, to move one, and to put the one that plays into it again (`move` and `enqueue`, which Aeri 0.5.1 knows; an older one may not). It tells up to fifty songs that are to come, which the
panel shows in place of the words if asked to. A song is asked for by its place and its id, so that Aeri does nothing if the queue has changed meanwhile.
A song is moved by the two lines at its end (`core/queue.rs`, `carry_song`): only the list is painted while it is dragged, and the list keeps the new order until Aeri tells it. If Aeri tells another one meanwhile, the song is let go.
Its own volume then takes the place of the one in the mixer, which would come on top of it.
Windows remembers the one in the mixer for ever. If it is low, both are made one (`aeri::alone`): Aeri as quiet as the two were together, and the mixer at its full once Aeri has
said that it is. The mixer is only turned instead when nobody tries to reach Aeri any more.

Aeri says every second where the song is, as long as anybody listens. What is no different from the last time does not even wake the interface. So the line is open only while Aeri is the player and can be seen as that, in the pill or in the home panel, or for a moment
after Ctrl and the wheel. Nothing is painted if only the time has moved on. If nobody answers it is tried five times, and then not before the card is opened again; nothing is said about it.

The heart is there only if Aeri and Windows name the same title and artist, letter for letter, and it shows what Aeri says, not what was clicked.

Of the songs that wait it tells the address of the picture. Aeri keeps small ones in `%APPDATA%\ytm-rs\data\thumbs`, and the name of the file
follows from the address (`kept_covers`). Those are read first. But it has only those it has shown itself, so the others are fetched, if the
setting is on: 120 pixels wide, when their row is painted, one after the other, and from three hosts only (`small_cover`), which cannot send us on to another. What
is no picture or too large is dropped, and what could not be had is not asked for again for five minutes. They stay in `covers`, 200 MB at most
(`covers_to_drop`, looked after with every hundredth), so nothing is fetched twice. Until one is there, a note stands in its place.

Shuffle and repeat of all other players go by way of Windows, if they let it (`Track::shuffle`, `Track::repeat`). Windows knows of no queue, so the
songs to come are there only with Aeri.

## Night light

The button that shows the desktop can be pulled, up or down, to switch the night light of Windows on or off (`Grab::Sky`, `night::Sky`); a click is still the desktop. The moon comes up as the sun leaves, and it is switched
near either end only, so nothing flickers in the middle. However fast the hand is, the sky takes its time (`Sky::step`): sun and moon change their size, so here the button is painted again for every frame, about two seconds
long and only then. Then the button keeps the sun or the moon, whichever is so. Windows switches it by itself too, so a thread sleeps until that value changes (`night::watch`). When it ends is up to the plan in the settings of Windows, and is only shown.

Windows has no door for this. Smooth writes the value that Windows' own switch writes (`core/night.rs`), and only if what is there looks exactly as known. If not, the page of the settings opens instead.
With `SMOOTH_TEST` it is another key.

## Lights

The button of the lights shows how bright they were when that was last known (`hue::Last`); it does not ask them for it.
The button of the lights can be pulled up and down to turn them (`Grab::Dial`, `hue::Dial`): all, or the one card that was chosen for it in the panel (`lights.dial`). If that one is away nothing is turned. Pressing it opens the lines to the lights, as nobody
knows how bright they are before; what was pulled until they answer is added then. There is no room below the button, so the pointer is put back where it was
pressed after every move and is not to be seen meanwhile. The button fills up with the level and goes back to the lamp shortly after, and the lines close.

The lights of Philips Hue are asked of their bridge, over version 2 of its own interface (`core/hue.rs`, `platform/hue.rs`), and only while their panel is open: the rooms and zones once,
the state of the lights every four seconds and a moment after each change. Closing the panel sends what was last asked for, and then the line is gone.

The bridge signs its own certificate, so Windows cannot say whether it is the right one. Smooth remembers its SHA-256 from the moment it is paired. Every connection is
compared with that when it stands and before anything is sent, in the callback WinHTTP makes there, and closed if it differs; the first request of each line carries no key, so a
Windows that no longer made that callback would be noticed before the key is out. What this cannot see is somebody who already sat in between while pairing.

The address is typed by hand and has to be one at home, in numbers; `hue::Lan` cannot hold any other. The key and the certificate's print are in `hue.bin`, encrypted by Windows for
this user (DPAPI), and nowhere else: not in the settings, not in a log.

A slider sends at most five levels a second for a light and two and a half for a group, since a group makes the bridge speak to every lamp in it. Those in between are dropped, the last never is. The bridge
takes 0 for its darkest, so the slider ends at 1 %, and off is only what the switch says.

A phone at home can turn the music and the volume from Apple's Shortcuts (`core/door.rs`, `platform/door.rs`), if that is switched on; otherwise nothing listens. The door is one address: the private one of the network that leads out, port 26550, and never
all of them. One thread sleeps in `accept` and takes one caller at a time, who has two seconds. It answers nobody but neighbours in the same network, and gives no answer at all to what is not exactly `POST /v1` with that address as `Host` and JSON of at most
1 KB; anything with an `Origin` is a web page and is dropped. The body is `{"t": time, "c": command, "v": value, "s": signature}`. The key never crosses the network: `inner = SHA256(key|t|c|v)`, `s = SHA256(key|inner)`, in small hex. The time is ISO 8601 with
its offset and may be 60 seconds off, but not from before the door was opened; a signature counts once. Ten wrong ones in a minute, and that sender is not listened to for ten minutes. The key is 120 bits of chance, kept with DPAPI in `door.bin`.
Commands are a fixed list (`Do::read`), and the value may stand after the command in `c` instead of in `v`; a link to a song is taken apart and made anew, so what arrives never reaches the shell. None works while Windows is locked. Browsers are left alone (`meant`): neither what plays there is touched or told, nor is one opened. The pill does not repeat what the phone shows of our answer (`echo`). `mute` is for the music alone (`App::hush`): the mixer of Windows mutes that program, and a sign takes the place of the cover in the pill until it is heard again. While it is muted the mixer is read about once a second, as it may be turned on again elsewhere; otherwise only for a moment when a player starts to play. `up`, `down` and `volume` are for the music alone too (`App::set_level`): they wait until the mixer, or Aeri, has said how loud it is. The answer is neither signed nor
encrypted: who controls the network could put another link in it. With `SMOOTH_TEST` the door is on 127.0.0.1:26551 only.

The page for the phone (`core/remote.rs`, `core/cert.rs`, `platform/remote.rs`, `platform/tls.rs`, `shell/remote.rs`) is a remote that Smooth serves itself, off by default. While it is on and a phone was let in, it listens at the private address of this computer, port 26560,
over TLS 1.2 by Schannel. Letting a phone in makes two certificates (P-256, 800 days): one that signs, whose key exists only in memory and is destroyed right after its two signatures, and the one that is shown, whose key Windows keeps for this user and never gives away.
The first is bound by critical name constraints to `<computer>.local` and this one address, so a phone that trusts it trusts it for nothing else. It reaches the phone from port 26561, over an open line, which is why the settings show its SHA-256; that port is open only while a code is.
A code has six digits, is good for ten minutes, one phone and five tries. The phone then holds 256 bits of chance in a cookie (`__Host-`, `Secure`, `HttpOnly`, `SameSite=Strict`), of which only the SHA-256 is kept, with DPAPI in `remote.bin`. There is one phone; the next takes its place.
Requests are taken from neighbours only, with exactly our name as `Host`, and whatever changes something needs our own `Origin` and JSON of at most 1 KB. `Ask` is the whole list of what can be asked for. It is music, and since the user asked for it also the lights, sleep and switching off: each has a switch of its own (`remote.lights`, `sleep`, `off`), all off by default and looked at in `pc_asks`, never only on the page. The page knows the lights by the cards of the panel (`State::light_cards`), hidden and put together ones included, and can switch none that is not among them; the lines to the lights are open only while that tab is. Sleep and switching off are an ordinary plan (`shutdown::Plan`) of at least a minute, which both sides can call off, and nothing is closed by force: a tap opens the drums of the sleep timer (`drums`), a finger that rests begins with one minute or calls off. While Windows is locked nothing is told and nothing works.
At most 24 lines at a time and 12 from one address; five seconds to greet or to finish a request. The page is told what changes over one line that stays open (`Board`, server-sent events), with a beat every 20 seconds; the app puts something up there only while somebody looks. The bars in its island are those of the pill: their levels go there about 16 times a second, and only while the page says that they can be seen. Browsers are left alone as with shortcuts, unless `remote.browsers` is on, which the page itself can turn as well; opening the page does not turn the pill.
The words grow by one number, `--g` in `kumanda.css`: every measure is worked out from it, so finger, spring and arrow drive the same thing and nothing can be left behind halfway.
The sleep timer runs here (`Tick::Sleep`), so it pauses the players also when the phone is gone; browsers only if they belong to the page. The card on the phone's lock screen is off by default: the page has to play silence for it, and stays connected out of sight only as long as that sounds. Playlists (`core/playlist.rs`) are those of Aeri's sidebar that the user made, read from `account_cache` in its `app.ron` when they are looked at; nothing else of that file is kept. Aeri names them itself from 0.5.2 on, and without either they can be added by their link; what a list is called, its picture and one song of it YouTube says to everybody by oEmbed, at most once for each while Smooth runs and only when they are looked at. Aeri has no command for them, so it is started with the link of that song and its list, which it hands to the copy that runs (Liked Music and private ones it only shows); its window comes to the front then. They are kept in `lists.json`, and the panel of the music shows the same. Moving covers are Apple's: Smooth reads the address Aeri has found, and the phone gets the film from Apple itself. Names of songs only ever become text on the page, which may load nothing but its own files and such films. With `SMOOTH_TEST` it is on 127.0.0.1:26562 and 26563, with a key of another name.

The lights of Govee are spoken to directly, over the LAN API they describe (`core/govee.rs`, `platform/govee.rs`), and only if that is turned on and the panel is open. Smooth asks the group 239.255.255.250 who is there, and
whoever answers is a card among the rooms. They answer to port 4002 and to no other, so only one program can do this at a time, and Windows may ask whether Smooth may listen. There is no key and no encryption: whoever is in
the network can switch them or pretend to be one. So an answer counts only from an address at home and only if it is just as described, orders go to where it came from and not to the address it names, and at most 32 are
remembered. No order is confirmed; how a light is afterwards is asked 0.9 s later. They know their model but not the name they have in Govee's app. With `SMOOTH_TEST` other ports on this computer are used.

Windows sends a question to a group into one network only, so it is asked in each network of this computer, and to everybody there as well. Lights that still do not answer can be given by their address in the settings.
If nobody is found and the Windows firewall has a rule that blocks Smooth, the panel says that this may be why; the rules are only read.

Every card can be hidden or put first in the settings. What was found is remembered by its id and name for that (`LightsCfg`), so the choice stays when a light is away for a while.

With more than one card there is one for all lights, of both makers. It is no group anywhere: `hue::each` says what every room and every light of Govee is told, and each goes its own way at the same time. A level makes all of
them equally bright. Whatever is off stays off as long as anything it is changed with is on, for a level and for a colour; only when all are off are all lit. Zones are left out, as their lights are in a room already.

Lights can be put together under a name (`hue::Merged` in `LightsCfg`), whoever made them. That too is no group anywhere: it is worked out from the lights each time (`Merged::group`), and every light is told by itself, never its room,
because a level still waiting for one lamp could otherwise light it again after the room was switched off. A room that is all in it has no card of its own.

Lights can go with a screen (`core/ambient.rs`, `platform/ambient.rs`), those of the button on the bar with all that was put together with one of them (`LightsCfg::synced`), and only while somebody has switched that on; it is never on after a start. Windows hands over each new picture of the desktop (desktop duplication),
the graphics card makes it at most 64 dots wide, and one colour and one level for each light are all that is left of it. A screen that stands still wakes nobody.
Lights of Hue in an entertainment area of the Hue app take 25 colours a second and are told 50 times, as packets get lost (`hue::Stream`), each from the part of the picture where the area says it is. That line is DTLS with a shared key, which Windows does not offer to programs, so `platform/dtls.rs` does the
little that is needed out of the ciphers Windows has; it was tried against OpenSSL. The key for it comes with being introduced, and was thrown away before 2.0. The bridge listens to nobody else for these lights until they are let go, so what they had comes back only after `Seen::Over`.
Without that key or an area they go the way of everything else, ten orders a second for all lamps together (`Queue::left`). Govee gets ten colours a second for each lamp (pairs 25, if somebody wants it quick), in one order, as colour and brightness apart make it flicker.
Two bars of Govee on one cable are one lamp in the network. They can take a colour for each part by a way that is not in Govee's papers, made for the program of Razer (`govee::Pairs`), so it is off until chosen; which bar comes first, which end of it, and how many parts it has they do not tell, hence the choices. After a minute without a word they go back by themselves, so they are told again every ten seconds.
The level each lamp had is the most it gets, unless somebody turns it meanwhile; that is for the screen only, and the old level comes back all the same. A lamp that is off is not lit for it, and one that is switched off meanwhile stays dark while the others go on (`Sync::hears`): on the quick way it is sent black, as the bridge lets go of all or of none, and is really switched off at the end. What it had before is given back at the end, also when Smooth is closed: colour and level in one order, and a moment later once more, as orders get lost while the bridge lets go of its lamps. Then it is listened to what they say, and those that are not as before are told again, four times at most (`App::unlit_heard`). A room is as bright as its lights (`Group::count`): what the bridge says of it may be from while they went with the screen.

A lamp that can change its colour has a dot in its row, and a click on it opens one line of eight (`core::tint::CHOICE`): four whites of a home and four colours. Only what the lamp can show is there. The bridge is told lamp by
lamp (`hue::spread`), as not every bridge takes a colour for a room; Govee gets `colorwc`. Lamps of different colours have a dot of three.

## The voice channel

Payments come from a table of Excel the user keeps (`core/payments.rs`), whose path is in the settings; without one nothing is read. Its first page needs the columns
Ödeme, Tarih and Durum. It is only read, never written, and nothing of it leaves the computer. The time of the file is looked at every five minutes and when the home panel
opens; what is paid is what Excel says. What is late, due today or tomorrow is said from nine in the morning, and
what is late or due today again at noon, three, six and nine in the evening, only while
somebody is at the computer and no game runs. As a message is soon gone, there is a sign next to the clock until it is clicked or all is paid; if something is late or due today it blinks for twelve seconds when
it comes and every twenty minutes, by a timer that is off otherwise, and never makes a sound. The settings can show it at once.
A payment can be put off to a day of the next two weeks, by a right click on the sign or a click on it in the calendar (`Later`). Until that day nothing
is said of it. Only Smooth knows of it; the table stays as it is, and once it says that it is paid, the new day is forgotten.

The Discord island shows the server, the channel and the microphone while one is in a voice channel, and for a moment who came. Outside of one it has no width and is not there, like the tray without icons.
All of it comes from Discord's own local RPC (`core/discord.rs` decides what is said, `platform/discord.rs` carries it), through the pipe `discord-ipc-0` to `-9`. No other way is used. The only things ever changed there are our own microphone and sound, by the two buttons on the island, and how loud we hear somebody, by the menu of their name.
The percentage is that of Discord's own slider, which is not the number RPC has; the curve between the two was measured, as Discord does not give it.
What is set from here is heard at once and Discord tells it when asked, but its own slider was seen to stay where it was. What is set there comes here.
That menu can also silence them, for us alone. The slider asks for one change at a time and then only for the last that was wanted. RPC has nothing to silence, move or remove somebody for all: that takes a bot on the server.
A right click elsewhere on the island has the way out of the channel, for oneself. The island goes when Discord says that we have left, not before.
Up to eight channels can be chosen in the settings to go to with a click (`Door`). Outside of any channel the island shows them, as long as there is a line to Discord;
inside of one they are in the menu. Which there are is asked with `GET_CHANNELS` once for each server one is in, so somebody has to have been in a channel of it.
While one is in none, their number of people is shown (`Watch`). Discord says when somebody comes to one of them or leaves, but not to which, so then all are asked
for once more, and nothing is asked in between. The click says `force`, which Discord wants when one is in another channel already.
Those without a place on the island are in the list behind its number.
They show what Discord answers, not what was clicked. Discord ties such a change to the program that made it: other programs cannot change voice settings meanwhile, and when Smooth goes, they fall back to what they were before.

The line exists only while the island is on a bar and there is a permission, or while Discord asks for one. Its thread waits for the pipe and for us at once and wakes for nothing else. Without Discord it looks for
the pipe after 30 s, then ever more seldom, down to every five minutes, and at once when a window of Discord appears.
A Discord that has just started and is not online yet says that it does not know the application, or that the permission is no good. As it has known both before, that is a reason to try again, not to give up. An answer that needs nobody has 15 seconds; the one to the question in Discord has no limit.

Whether we share our screen is asked for only if that is switched on, as it takes a new permission (`STREAM`). `SCREENSHARE_STATE_UPDATE` and `TOGGLE_SCREENSHARE` are not in Discord's documents but in those of others
(docs.discord.food). Discord asks what to share in its own window, which may be behind others, so it is brought to the front first. Refused, the old permission goes on as before. It is about ourselves alone: RPC says of nobody else whether they share theirs.

The application at Discord is the user's own, since `rpc` is given to unapproved applications only for their owner and testers. Smooth asks for `rpc`, `rpc.voice.read` and `rpc.voice.write`, and proves itself with PKCE instead of a
secret, which a program anybody can read could not keep; so the application has to be a public client. The tokens are in `discord.bin`, encrypted by Windows for this user (DPAPI, `platform/vault.rs`). They are renewed a day
before their week is over, on the way in, and once if they are refused; after that it is said in the settings and nothing is tried until something changes. Deleting them takes the same lock as writing, so a late answer cannot bring them back.

`web.rs` only fetches, with one exception: `discord_tokens` posts a form to `https://discord.com/api/oauth2/token`. The address is written there, redirects and cookies are off, and at most 64 KB are read.

What comes in is not trusted. A frame over 1 MB ends the connection, odd JSON is nothing, names lose their control characters and end after 64, and at most 512 people and 32 servers are remembered. We listen to a channel before asking who is in it,
so nobody is missed, and those who were there are no news. One notice is shown and at most one of each kind waits; people who do the same meanwhile are counted in it, and it stays no longer than three times its time.
Up to four of those who are there are shown, with a ring each that is a green dot while they speak. They keep their places; somebody else who speaks takes that of who has been silent for longest. The first place is always our own.
Whoever has switched off the microphone or all sound has a sign for it where the ring would be, so nothing moves when they do. Discord says when each begins and stops,
only while that is wanted, and the island is painted for it at most five times a second. The dot does not blink, which would need painting all the time.

A copy with `SMOOTH_TEST` looks for `smooth-test-discord-0` instead, so that a script can play Discord and the real one is left alone.

A click on the server or the channel opens Discord there, and one on a name the profile of that person, over `discord://-/…`. Such an address is made of checked ids only, never of anything people have
written, and has not been measured for profiles, as Discord does not document it. The conversation itself cannot be opened: it has an id of its own, and RPC tells it only to programs Discord has approved.

## Batteries of devices

A wrong level is worse than none, so `core/battery.rs` turns away whatever it does not fully understand, and what has no known battery is not shown.

Windows keeps Bluetooth levels at parts of a device. An iPhone has two: the battery service of its low-energy side, and what the hands-free profile
heard last, which stays there long after and only knows steps. Parts belong to a device by the Bluetooth address in their id, never by name, and
the two sides of a phone by the container Windows puts them in. The battery service counts first, a phone's hands-free level never does, and two answers that differ are none.

Receivers are asked over HID, by `platform/hid.rs`. Only the products named there are opened, each for a moment, and only questions are sent: `00 b0` to the Arctis Nova 7 Gen 2,
and over HID++ to the G PRO Wireless where its battery feature is, then what it says. That mouse has only 0x1001, the voltage; the percentage is worked out with the curve
from Linux, so the bubble says “about”; the maker's program may use another curve and differ by a little. The maker's program hears the same answers, so each question carries a number of its own: an answer does not say what was asked, and taken for that of another it would lead astray. Only the first function of a feature is used, which only tells.
A question wakes a mouse that sleeps. So when it is its turn nothing is sent: Smooth listens for its next move, which Windows reports by device, asks then, and stops listening.
Its last level counts for a quarter of an hour. On its cable it is another device, `C088`, and the receiver hears nothing of it, so it is asked there. The current raises the voltage:
88 % became 100 at once. So while it charges there is no percentage, and the bars stay where they were before, until it says that it is full.

The receiver of a headset also says by itself when the button of its microphone is pressed: `52 00 01`, and `52 00 00` when it is on again. Smooth opens that interface only to read, and only while the
island can be seen; the thread sleeps until something comes, and nothing is sent. How it was before is in the same answer as the battery, which was measured on an Arctis Nova 7 Gen 2.
The first patch that described this for Linux reads the same bytes. A Nova 4 does not say it: on a real one four presses of the button brought no report on any interface, and its answer to the question for the battery, asked every second, stayed the same. Listening to the microphone for silence would tell, but would keep it open all the time, so for that headset there is no sign.

The Arctis Nova 4 is asked like the Nova 7 and answers in steps of a quarter, so the bubble says “about” there too. The Rival 3 Wireless Gen 2 has a question of its own, `aa 01`. Both are written after what others found out
(Linux-Arctis-Manager, Arctis Sound Manager, rivalcfg) and have not been heard here. Those who describe the mouse do not agree on its answer: one that does not repeat the question counts only if a second one says the same.

If Logitech G HUB runs, it is asked first, by `core/ghub.rs` and `platform/ghub.rs`, over the web socket at port 9010 of this computer that its own window uses. It knows the percentage, also while the mouse charges, and nothing is sent to the mouse.
Nobody promises that this stays as it is, so whatever is odd there counts as no answer, and the mouse is asked as above.

The bars are green from 50 % on, orange below, and red up to 25 %. The word about a low battery comes later, with the last bar.

Every five minutes is enough, and only while the island is on a screen that is on. Its menu can ask sooner, ten seconds after the last time at the earliest, and says what it found. The word about a low battery comes from the same look, so there is none without the island.

## Prices

`core/rates.rs` knows three sources, chosen in the panel of the island together with the price to show: the market (Truncgil), the list of the central bank (TCMB) and Altınkaynak. Only the chosen one is asked, and only
while the island is on a screen that is on: every quarter of an hour. TCMB settles its list once a working day at 15:30, so it is
asked from 15:35 on and only if that list is not there yet, half-hourly for three hours at most; then not before the next working day, also after a restart. TCMB tells apart what is paid for banknotes and has no gold; the others have two prices.
Only the market says how far a price has moved today. The others are compared to prices of an earlier day (`Rates::base`), and the panel says of when they are: the list of the bank to the one before
it, which is asked for by its date once, and Altınkaynak to the last ones Smooth had on an earlier day, or on the first day to the first ones. The last prices of each are kept in a file of their own. An answer that lacks one of the prices counts as none.

## Switching the computer off

The home panel can switch the computer off after a while (`core/shutdown.rs`). It says so five minutes and one minute before, also to those who do not want to be disturbed, and a click on that leads to where it can be called off.
It goes by the clock: a moment the computer slept through is over two minutes later. The plan lives in memory. When Smooth is closed with such a plan or a timer that runs, it writes them down and leaves a tiny process behind (`shell/later.rs`, `--later`), which waits,
warns in a window of Windows with a button to call it off, and ends when nothing is left. The next copy asks it to stop, and it writes down what is left for that one. What was written down more than two minutes ago does not switch anything off,
and after a restart of Windows nobody waits any more.
Nothing is forced, so a program with something unsaved can still stop it. A copy with `SMOOTH_TEST` only says that it would.
The same plan can send the computer to sleep instead (`Plan::sleep`). There is one plan at a time. One that was missed because the computer slept already says nothing.
How long something takes is chosen on two drums (`core/drum.rs`): they follow the hand, run on when they are let go and always rest on a number. They ask for frames only while they turn.

## The weather behind its panel

`core/air.rs` says what is in the air for a weather and how each thing moves, as loops; `views/air.rs` gives it colours, and `compose/air.rs` hands the loops to the compositor. So it moves without the program doing anything, and it is gone with the panel.
Without animations it stands still. It is the same every time, so painting the panel again does not make it jump.
What is seen hangs on the sky, on day or night, on how much comes down and on the wind (`air::Scene`). The weather is asked for every half an hour only, so whether it is night is worked out from sunrise and sunset, which come with it (`Weather::lit`). A ray of the sun is one bar through its middle: half a turn is a whole loop.

## Diaries

The button of the *Günlük* island stands alone at the top left, or with the other islands (`diary.corner`). The corner belongs
to windows first: while one reaches it the button is gone, and the search still opens the shelf. The window (`What::Diary`) is
one of those that stay, and goes from room to room: the shelf, the cover, the safe, the open book.

- `core::diary` has the books, how pages follow each other, how text that does not fit flows on to the next page, and what is
  written. A book is a list of leaves; the first lies alone on the right, after that they come in pairs. *Bitir* stamps what was
  written since the last time as one memory. The list of memories is made from the leaves and never kept on its own.
- A locked book is encrypted with AES-256 (GCM) under a random key. That key is kept twice, once under the six digits and once
  under the answer to the question, both through PBKDF2 (SHA-256, 600 000 rounds), on a thread of its own. So a forgotten
  password can be replaced without the answer ever being written. After five wrong tries there is a wait that grows.
- What this does not do: six digits are a million, so whoever has the file and patience can try them all outside Smooth. The
  waiting only holds within the program. Name, cover, number of memories, day of the last one and the moods are readable.
- An open book that has a lock is shut when its window closes or the screens go dark. Text copied from a page is marked so that
  neither the list of Windows nor ours keeps it.
- Nothing here uses the network, and `--uninstall` leaves the folder alone unless you say that your lists shall go too.

A cover, a page and the door of the safe are turned by the compositor (`parts::Turn`): two painted sides around their left edge,
over a page that is already painted as it will be. `desk.swing` has a number, and a surface plays each number once.

## Numbers on icons, downloads and drives

Programs tell the taskbar about their numbers and how far they are. `platform/badges.rs` reads the ones of packaged apps; the rest arrives at a window of our own
tray host that stands in for the taskbar's (`platform/tray.rs`), and is handed on to the real one. Explorer's own window is not touched.
`platform/downloads.rs` waits for Windows to tell that a file is complete in the folder for downloads; it does not look by itself.
A drive that can be pulled out (`platform/drives.rs`) is looked for when Windows says that one came or went.
The graphics card is read through the counters of Windows (`platform/counters.rs`, `platform/gpu.rs`), and only while something shows it. Its temperature is asked for only when it is wanted.

Steam and qBittorrent have no way to tell anybody how far they are, so their own files are read (`platform/clients.rs`), and only while the island is on some
screen: every second while something moves, every four seconds otherwise. Steam writes its manifests when it begins or stops, its `content_log.txt` all the time.
The libraries are gone through only when that log has grown, as they may be on disks that sleep. `State::within_limits` cuts every list that is filled from
outside before each picture, so that a mistake in what fills it cannot make it grow for ever.

Downloads share the place of the clock (`State::fetch_host`, `State::face`) unless that is switched off. The clock alone gives the width, so turning from one
to the other changes no size. A new download looks in there once for a few seconds (`State::fetches_come`). If somebody
has turned to the downloads they stay, a new one falls in from above, and ten seconds after the last one the clock comes back.

Questions for the assistant on this computer and the lists of the home are further sides of that place (`GUESTS`, `State::sides`, `State::face_to`). With two
sides a pull is one step, with more it opens the drum. `platform/ask.rs` hands the question to the pipe of the assistant and starts it first if nobody listens there. The text never goes on a command
line, where any program could read it, and is not kept. The other end treats it as text typed into its field: it cannot save, delete or confirm anything there.

The lists a home has in common have no server. Each computer keeps all of them (`core/share.rs`), and two that meet take the later word on every thing, so it does
not matter who was switched off when. What is deleted stays as a mark for a while, or an old copy would bring it back. `platform/share.rs` calls into the home
network when something has changed and every 20 minutes, in case a call got lost; only those who know the key of the group understand it. Six digits are too few to
be a key, as whoever listens could try them all at home. So both sides agree on a key first and then prove the code to each other bit by bit: a wrong guess is
noticed at once and costs the code, and there are only a few new ones. What is written stays a draft until it is confirmed, so that others do not see half a list grow.

Programs paint the badges on their buttons themselves, mostly a small red spot with a number. `core/badge.rs` takes the number off the spot, so that it can be
painted in the colours of the bar and in the middle. Any other picture stays as it is.

## What the sound comes out of
The sign of the volume is pulled like a song in the pill, but the output is only switched when the drum has come to rest: some take a second
to wake up, and those passed on the way are not meant. The signs of headphones and monitors are those with sound in them, as plain headphones stand for a battery.
The phone gets names and places, never the ids of Windows.

## Starting with Windows
A task of the user (`platform/logon.rs`), since the programs in the `Run` list are started one after another: Smooth came up to three minutes after signing in.
No administrator is needed for it. A task has a priority of 7 unless told otherwise, which slows down the program and all it starts. The entry in the list goes
once there is a task, and is used again where none can be made.
The greeting goes by the time of signing in (`util::signed_in`), not by how long the computer has been on: with fast startup that goes on over night. It comes again after sleep, and after half an hour of darkness (`logon::returns`): a screen goes dark by itself after minutes, also while somebody only reads.

## Uninstalling

Windows has a list of apps and a list of uninstallers, and nothing that ties one to the other. `core/removal.rs` does, by the name without its
version, the program the entry shows as its icon, and the folder. A folder that holds several entries proves nothing, and two entries that fit equally
well are none. Then, and for everything without an entry, the menu leads to *Installed apps* in the settings of Windows.

Packages are removed by Windows directly, games by Steam, and the rest by their own uninstaller. Quite a few of those ask nothing, so Smooth does, and
names what the entry says: “Git”, not the “Git Bash” that was clicked. As uninstallers copy themselves elsewhere and end at once, the end of the
process means nothing. An app counts as gone when its entry is, and only then do its pins go.

## Updating

A release of the original would take the place of what was added in this copy. So only those of its own repository count (`REPO` in `core/release.rs`): the page, the address of the file and the one for those who signed in all have to be there, under the same version.

`shell/update.rs` does it, `core/release.rs` reads what GitHub says. Smooth looks for a new version when the button in the settings is pressed. If the switch below it is on, it also does so 40 seconds after it starts and every six hours, and tells about each
version once. It never installs anything by itself.

A release counts if it is neither a draft nor a preview, its number is higher, and it has a file `smooth.exe` in this repository with a
SHA-256 sum. The sum is the one GitHub works out for every uploaded file, and nothing is run before it matches. It guards against a broken download, not
against somebody who can publish releases here; that would take a signature.

A running program cannot be overwritten, but it can be renamed. So:

1. The download goes next to the program as `smooth.new.exe`, and has to answer `--version` with `Smooth x.y.z`, the version it was announced as.
   A file for another processor, or one that a virus scanner took away, fails here, while nothing has changed yet.
2. The program is renamed to `smooth.old.exe`, the new one to `smooth.exe`.
3. `smooth.old.exe --handover` waits for the running copy to end, starts the new one and watches it for 20 seconds. If it ends badly or has no
   windows by then, the names are changed back, the old version starts, and says what happened.
4. The new copy deletes `smooth.old.exe` once that is over.

So two things have to stay as they are, because older versions rely on them: the name of the file in a release, and the answer to `--version`.

GitHub answers “not found” for a repository that is not public. In that case Smooth asks `gh`, GitHub's own command line tool, if it is installed;
it signs in by itself, and Smooth never sees a token.

## Files

In `%LOCALAPPDATA%\Smooth` (or the folder in `SMOOTH_HOME`):

| | |
|---|---|
| `payments.json` | which reminder of payments was said last, which was looked at, and what was put off |
| `config.toml` | settings; a wrong value falls back alone, an unreadable file is kept as `config.broken.toml` |
| `todos.json`, `events.json`, `screen.json` | your data |
| `stash.sealed` | what was copied, sealed for this account of Windows; an older `stash.json` is read once and then deleted |
| `lamps.json` | how bright the lights were last |
| `discord.bin` | what lets Smooth in at Discord, encrypted; of no use on another computer |
| `diary` | `shelf.json` with covers and moods, and a file for each diary, encrypted if it has a lock |
| `stash` | the pictures that were copied |
| `lyrics` | the words of songs, a file each, and by how much they are late |
| `taskbar.txt` | there only while the taskbar is hidden |
| `timer.json`, `off.json` | there only between two copies, or while a timer is paused: the timer, and when to switch off |
| `update.json` | which version ran last, and which one you have been told about |
| `claude.json` | the last plan limits Claude Code reported |
| `crash.txt` | the last panic, if there was one; it is not sent anywhere |

Every file is written next to the old one and then swapped in, so a power cut leaves either the old or the new version.

## Before a release

`scripts/measure.ps1` watches the copy that is running, and the notification service of Windows, for 45 seconds: what they write, how busy they are and whether
they grow. It ends with 1 if something is over its limit. 1.4.4 had no such look, and made that service write gigabytes.

## Trying things

- `smooth --try` starts beside the taskbar and takes no keys.
- `smooth --render <view> out.png [light] [pl|ru] [scale=1.5] [wall=picture.jpg]` paints one view with made-up data and no window: `bar`, `home`,
  `month`, `notes`, `start`, `search`, `clips`, `clips-pictures`, `shot`, `quick`, `wifi`, `sound`, `weather`, `lyrics`, `lyrics-pill`, `aeri-lyrics`, `aeri-queue`, `aeri-lists`, `switcher`, `settings-look`, `widget-ai`, `lights-open`, `pill-timer`, `update`, `updating`…
- `smooth --render layers <folder> <view>…` takes views apart: the content without the glass, icons on their own, and `layers.json` with where it all goes.
  Views can have a value there, such as `pill-volume:0.4` or `search:timer 10`. Pictures and the film are put together from these.
- `SMOOTH_HOME` is the data folder. Two copies with different folders can run at once.
- `SMOOTH_SCREEN=1` uses that monitor only, counted from 0; `1,2` uses both. `SMOOTH_TEST=1` is for automatic checks: the program takes neither the focus nor the clipboard.
  For the lists of a home `SMOOTH_TEST=2` is another computer, up to 4.
- `cargo run -p smooth-platform --example probe -- <part>` prints what the platform layer sees.

## Left out on purpose

- An assistant to chat with: not before 1.0. It needs keys, a renderer for answers, and a good reason to be in a shell.
- Updates that install themselves: a shell should not restart in the middle of something.
- Replacing Win+Tab and virtual desktops: Windows has no public interface for them.
