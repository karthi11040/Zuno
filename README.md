<p align="center">
  <img src="docs/images/zuno-logo.png" width="96" alt="Zuno logo">
</p>

<h1 align="center">Zuno</h1>
<p align="center">A fast, native shell for Windows 11: a frosted top menu bar with Dynamic Notch, auto-aligned widgets, floating glass dock, desktop widgets, and desktop groups.</p>

<p align="center">
  <img src="docs/images/mac-desktop.png" width="100%" alt="Zuno desktop showing top menu bar, Dynamic Notch, auto-aligned widgets, bottom dock, Clock, Calendar, System, Weather, Sticky Notes, and Desktop Group">
</p>

<table>
  <tr>
    <th align="center">Top Menu Bar &amp; Dynamic Notch Strip</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/top-notch-strip.png" width="100%" alt="Top menu bar with Windows mark, active app name, menus, curved greeting and battery Dynamic Notch, and right status cluster"></td>
  </tr>
  <tr>
    <th align="center">All Enabled Top Widgets Auto-Aligned</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/top-widgets-strip.png" width="100%" alt="Top menu bar showing all enabled widgets auto-aligned around the Dynamic Notch and right status cluster"></td>
  </tr>
  <tr>
    <th align="center">Floating Bottom App Dock Strip</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/bottom-dock-strip.png" width="75%" alt="Centered floating bottom app dock"></td>
  </tr>
</table>

<table>
  <tr>
    <th align="center">MacBook Style Top Bar &amp; Dock</th>
    <th align="center">MacBook Style Bar with Enabled Top Widgets</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/mac-bar.png" width="100%" alt="Zuno MacBook-style top menu bar, black curved greeting and battery notch, weather/status cluster, and bottom dock"></td>
    <td align="center"><img src="docs/images/mac-widgets.png" width="100%" alt="Zuno MacBook-style top menu bar with auto-aligned enabled widgets"></td>
  </tr>
</table>

<table>
  <tr>
    <th align="center">Dark Theme — Quick Settings, Home Panel &amp; Start</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/dark.jpg" width="100%" alt="Dark theme: quick settings, home panel and Start above the bar"></td>
  </tr>
</table>

Zuno takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings. It is one native program
written in Rust, drawn by the compositor that Windows itself uses. No browser engine, no background service, no account.

> **State: 1.0, young.** It runs, and it is careful with your taskbar, but it is young, so expect
> rough edges. `zuno --try` starts it next to the normal taskbar and changes nothing.

## What it does

**The bar** has one island per thing: clock and status, the pill, apps, memory, processor, disks, network, AI plan limits, GitHub
activity, currency rates, notes, screen time, wallpaper, and pinned tray icons. Drag islands and apps to reorder them, or choose
which islands appear under *Settings → Bar*. Icons grow under the pointer, windows show live previews that can be dragged to where
the window should go, and a program that wants you turns amber. The bar appears on every screen (or the main one alone), at the
bottom or at the top, and always stays centred. It can hide by itself, always or only while a window reaches it: touch the edge
of the screen and it comes out from under the pointer, spreading to both sides.

Hover over a player on the bar to play, pause or skip tracks from its window preview. Zuno shows the controls the
player offers to Windows when it can match the app to a single media session. Turn off *Settings → Home panel → Music*
to hide these controls.

**MacBook style and the Notch.** Turn on *Settings → Bar → MacBook style* for a menu bar along the top, a dynamic solid-black curved Notch in the center, and a centred dock along the bottom.

- The **top menu bar** takes 55%, 70%, 85% or 100% of the screen width and keeps non-fullscreen opened or restored windows cleanly below it. On the left sit the Windows mark (system menu), active app name, and **File**, **Edit**, **View**, **Go**, **Window** and **Help** menus; on the right sit Weather, Battery percentage and bar, Wi-Fi, Sound, Control Center, Search and the clock (`Mon Dec 28  9:17 AM`).
- **Auto-aligned top widgets:** Enable any combination of **Memory**, **Processor**, **Disks**, **Network**, **AI limits**, **GitHub**, **Currency**, **Notes**, **Screen time**, **Wallpaper**, and pinned **Tray icons** under *Settings → Bar → Islands* — they automatically appear across the top bar around the Notch and right status cluster without overlapping menus or the Notch.
- The **bottom dock** shows your apps in four sizes (*Small* to *Larger*). It stays on the desktop, steps aside while a window is open, and comes back when the pointer touches the bottom edge.
- **Dynamic Notch:** In *MacBook style* or *Standalone Notch* (*Settings → Notch*), displays the golden sunrise icon, greeting and circular battery ring at rest, expanding fluidly for live media controls and sound waves, timers, device alerts, login codes, notifications and screenshots.

<table>
  <tr>
    <th align="center">Dynamic Notch — Active Media Controls</th>
    <th align="center">Classic Bottom Bar Islands Layout</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/mac-music.png" width="100%" alt="Active media controls and waveform inside the Zuno Notch"></td>
    <td align="center"><img src="docs/images/bottom-bar.png" width="100%" alt="Classic bottom bar islands layout"></td>
  </tr>
</table>

**It answers to the touch.** Icons give way when pressed and hop when they open something, until its window is there. Buttons
light up from the point of the click, and islands rise to meet the pointer. There is a calm style without the bounces, and
three speeds.

**The pill** in the middle (or the top notch) shows what matters now: music with a live sound wave, synced lyrics and a seek bar
when split at the top, a running timer or focus session, an upcoming event within the hour, a notification, volume or brightness
changes, device and power alerts, a screenshot, or a login code to copy. Click it and it becomes the **home panel**:

- music player with cover art, player switcher, seeking, and synced lyrics from lrclib.net;
- timer (with presets and custom lengths that survive updates) and quiet focus mode;
- stash: the last things you copied, and files or text you dropped on the pill, ready to be dragged out into any program;
- to-do list, Windows notifications, and a week/month calendar with `.ics` feeds. “Dentist at 3 pm tomorrow” is enough to add an
  event.

**Notes and Notepad.** Open the Notes island (or the button in Home, or <kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>N</kbd>) to search,
create, rename, edit and delete local plain-text and Markdown notes kept in `Documents\zunonotes` (deleted notes move to `.trash`).
Pop any note out into the standalone **Notepad** window with your note list beside the editor.

**What you copied** opens with <kbd>Win</kbd>+<kbd>V</kbd>: texts, links, colours, files, login codes, and pictures you can
actually see. Filter by *All*, *Pictures* (in a grid), *Texts* or *Files*, type to search, use the arrows to choose, and
<kbd>Enter</kbd> puts it right where you were typing (or drag any item directly into another app). What you use often can be kept
for good.

**A screenshot** flies into the pill and waits there for 90 seconds. Drag it straight into a chat or a folder, or point at it for a
closer look and *Draw on it*. If you do nothing, it goes away by itself and stays in the clipboard list if you need it later.

<table>
  <tr>
    <th align="center">Clipboard History &amp; Screenshot in the Pill</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/clipboard.jpg" width="100%" alt="The clipboard list and a screenshot in the pill"></td>
  </tr>
</table>

**Start and search** open with the Windows key (or <kbd>Win</kbd>+<kbd>S</kbd>): pinned apps, recent files, installed apps, Steam
games, Windows settings pages, open windows, Zuno commands, indexed files across your drives, sums (`2*(3+4)`, `15% of 80`,
`sqrt(2)`), timers (`timer 10`, `timer 1.5h`), web addresses, search shortcuts (`yt`, `gh`, `wiki`, `maps`, `so`, `crates`), and web
search with Google, DuckDuckGo, Bing or Brave. A right click on an app pins it to Start or the bar, runs it as administrator,
shows where its file is, opens its Store app settings, or uninstalls it.

**Alt+Tab** shows live windows in an adaptive grid. Type to filter, press `1`–`9` to jump, or <kbd>Delete</kbd> to close.

**Bar islands and live panels.** Add or reorder islands in *Settings → Bar* or by dragging them along the bar:

- **Memory** and **Processor**: live ring or sparkline on the bar; click for detailed charts and the top six processes.
- **Disks**: shows free space or drive activity; click for every drive's usage, free space and Windows Storage Sense.
- **Network**: shows down/up speeds in `MB/s` or `Mbit/s`; click for live traffic graphs and **Ports** to see listening TCP ports
  and end a process.
- **AI plan limits**: rings, percentages or account names on the bar, with inner rings for longer weekly limits. Click to see
  what is left or used, reset countdowns, and pace warnings. Reads from **Claude Code** (via its status line), **Codex** session
  files on your PC, or [any local JSON file or `https://` URL](#limits-from-anywhere).
- **GitHub**: today's count and the last seven days on the bar; click for a 24-week contribution graph with a year selector, day
  counts and streak stats.
- **Currency**: live exchange rate between two chosen currencies (such as `USD`, `EUR`, `GBP`, `INR`, `JPY` and `BTC`); click
  to swap or pick a target currency.
- **Screen time**: top three apps and total time today on the bar; click for a 7-day chart (browsable back 60 days) and per-app
  totals kept locally on your PC.
- **Wallpaper**: thumbnail on the bar; click to switch among recent Windows wallpapers.

<table>
  <tr>
    <th align="center">Memory &amp; Top Processes</th>
    <th align="center">Network Traffic &amp; Ports</th>
    <th align="center">Disks &amp; Storage</th>
    <th align="center">AI Plan Limits</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/widget-memory.png" width="100%" alt="Memory panel and top processes"></td>
    <td align="center"><img src="docs/images/widget-network.png" width="100%" alt="Network traffic charts and listening ports"></td>
    <td align="center"><img src="docs/images/widget-disk.png" width="100%" alt="Disks usage and Windows Storage Sense panel"></td>
    <td align="center"><img src="docs/images/widget-ai.png" width="100%" alt="AI plan limits panel"></td>
  </tr>
  <tr>
    <th align="center">GitHub Contributions</th>
    <th align="center">Screen Time</th>
    <th align="center">Month Calendar &amp; To-Do</th>
    <th align="center">Quick Settings &amp; Tray</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/widget-github.png" width="100%" alt="GitHub contribution graph panel"></td>
    <td align="center"><img src="docs/images/widget-screentime.png" width="100%" alt="Screen time chart and per-app totals"></td>
    <td align="center"><img src="docs/images/month-calendar.png" width="100%" alt="Month calendar and to-do panel"></td>
    <td align="center"><img src="docs/images/quick-settings.png" width="100%" alt="Quick settings panel"></td>
  </tr>
</table>

## Settings

<table>
  <tr>
    <th align="center">Settings — Bar &amp; Islands</th>
    <th align="center">Settings — Dynamic Notch</th>
    <th align="center">Settings — Desktop Groups</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/settings-bar.png" width="100%" alt="Settings - Bar and Islands customization"></td>
    <td align="center"><img src="docs/images/settings-notch.png" width="100%" alt="Settings - Notch controls"></td>
    <td align="center"><img src="docs/images/settings-groups.png" width="100%" alt="Settings - Desktop groups and widgets"></td>
  </tr>
</table>

<table>
  <tr>
    <th align="center">Settings — General</th>
    <th align="center">Settings — AI Limits</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/settings-general.png" width="100%" alt="Settings - General"></td>
    <td align="center"><img src="docs/images/settings-ai.png" width="100%" alt="Settings - AI limits"></td>
  </tr>
</table>

**Desktop groups and widgets** (*Settings → Desktop groups*) place glass panels directly on the desktop layer below open windows:

- **Desktop groups**: named glass containers where you can drop files, folders and programs (they stay where they are on disk). Move
  by the header with magnetic snapping, roll up with a click, resize from the corner, reorder items or drag them between groups, and
  set custom icons, tabs and glass opacity.
- **Eight desktop widgets**: **Photo** (rotates pictures every 5 minutes or keeps one, and shows the date on hover), **Clock**
  (three faces), **Calendar**, **Weather**, **Music** (with cover, wave and controls), **Battery**, **System** (CPU, RAM and disk
  gauges), and **To do** (sticky notes synced with Home).

<table>
  <tr>
    <th align="center">Clock Widget</th>
    <th align="center">Calendar Widget</th>
    <th align="center">Sticky Notes / To-Do Widget</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/zone-clock.png" width="100%" alt="Clock desktop widget"></td>
    <td align="center"><img src="docs/images/zone-calendar.png" width="100%" alt="Calendar desktop widget"></td>
    <td align="center"><img src="docs/images/zone-todo.png" width="100%" alt="Sticky notes and To-Do desktop widget"></td>
  </tr>
</table>

<table>
  <tr>
    <th align="center">Desktop Group</th>
    <th align="center">System Monitor Widget</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/desktop-group.png" width="100%" alt="Desktop Group container"></td>
    <td align="center"><img src="docs/images/zone-system.png" width="100%" alt="System monitor desktop widget"></td>
  </tr>
</table>

**Quick settings** (<kbd>Win</kbd>+<kbd>A</kbd>) hold Wi-Fi (with network picker), Bluetooth, sound output and a per-app volume
mixer, brightness (external and HDR monitors too), power mode and plans, quick tiles (*Quiet*, *Focus*, *Dark/Light*, *Screenshot*,
*Colour picker*, *Night light*, *Cast*, *Accessibility*), and the icons other programs keep in the notification area.

<table>
  <tr>
    <th align="center">Light Theme — Weather, Home Panel &amp; Start</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/images/light.jpg" width="100%" alt="Light theme: weather, home panel and Start"></td>
  </tr>
</table>

Colours follow the wallpaper or Windows' accent. There is a dark and a light theme, live blur, blurred wallpaper or solid glass,
custom fonts, four interface sizes, seven languages (English, Polish, Spanish, French, German, Hindi and Tamil), keyboard control
everywhere, names and values for screen readers, and no movement when Windows is told to show no animations.

| Keys | |
|---|---|
| <kbd>Win</kbd> or <kbd>Win</kbd>+<kbd>S</kbd> | Start and search (<kbd>Ctrl</kbd>+<kbd>Enter</kbd> runs a result as administrator) |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | that app on the bar; with <kbd>Shift</kbd> a new window |
| <kbd>Win</kbd>+<kbd>A</kbd> | quick settings |
| <kbd>Win</kbd>+<kbd>B</kbd> | focus the first notification-area icon in quick settings. Use the arrows to choose one and <kbd>Shift</kbd>+<kbd>F10</kbd> or the Menu key to open its menu |
| <kbd>Win</kbd>+<kbd>V</kbd> | what you copied; <kbd>Ctrl</kbd>+<kbd>Enter</kbd> copies it without pasting, <kbd>Ctrl</kbd>+<kbd>P</kbd> keeps it, <kbd>Ctrl</kbd>+<kbd>Tab</kbd> cycles *All*, *Pictures*, *Texts* and *Files* |
| <kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>N</kbd> | Notes |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | live window switcher; type to filter, <kbd>1</kbd>–<kbd>9</kbd> to jump, <kbd>Delete</kbd> to close |
| middle click on an app | new window by default. Turn on *Settings → Bar → Apps → Middle-click to close an app* to close all its windows instead |
| drag a window's preview | move the window there, also to another screen; <kbd>Esc</kbd> puts it back |
| right click | menu; <kbd>Shift</kbd>+right click on a notification-area icon to pin it, unpin it or end its program |

Each of these Windows keys can be handed back to Windows under *Settings → Shortcuts*.

Zuno also registers global <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Shift</kbd>+Letter shortcuts (skipped if another program already
claims that letter):

| Letter | Action | Letter | Action | Letter | Action |
|---|---|---|---|---|---|
| <kbd>H</kbd> | Home panel | <kbd>P</kbd> | Processor | <kbd>U</kbd> | Screen time |
| <kbd>S</kbd> | Start and search | <kbd>D</kbd> | Disks | <kbd>W</kbd> | Wallpaper |
| <kbd>Q</kbd> | Quick settings | <kbd>N</kbd> | Network | <kbd>I</kbd> | Toggle Notch |
| <kbd>V</kbd> | Clipboard | <kbd>A</kbd> | AI limits | <kbd>K</kbd> | Toggle Desktop groups |
| <kbd>O</kbd> | Settings | <kbd>G</kbd> | GitHub | <kbd>J</kbd> | New Desktop group |
| <kbd>F</kbd> | Weather | <kbd>C</kbd> | Currency | <kbd>X</kbd> | Toggle Do not disturb |
| <kbd>M</kbd> | Memory | <kbd>E</kbd> | Notes | <kbd>R</kbd> | Hide / Show the bar |
| | | | | <kbd>L</kbd> | Colour picker |

Turn on *Settings → Bar → Floating panels* to open Start, search, quick settings and other panels above the bar without moving its icons.
If the bar is at the top, panels open below it. Turn the switch off to let the islands expand again.

To show the bar on the main monitor alone, turn off *Settings → Bar → On every screen*. With a bar on every screen, *Open apps* below it chooses
whether each shows all open apps, all on the main screen and own elsewhere, or only those with a window on that screen.

To keep a notification-area icon on the bar, open quick settings and choose *Pin icons* beside *In the background*.
You can also use *Settings → Bar → Tray icons*. Pinned icons appear together while their apps are running.
Drag the group to move it. When space runs out, select the count to see the rest in quick settings.

## Your taskbar always comes back

Replacing a part of the system is only acceptable if it can never leave you without one.

- What the taskbar was like is written down **before** it is hidden.
- A second, tiny process waits for the first. When Zuno quits, crashes or is killed, even together with its process tree, that one
  puts the taskbar back. After a crash it also starts Zuno again, unless it had been running for less than a minute.
- No system file is touched, nothing is injected into other programs, no administrator rights are needed.
- If all else fails: `zuno --restore`.

## Getting it

Download `zuno.exe` from the [latest release](https://github.com/karthi11040/Zuno/releases/latest). It is one file:

```
zuno.exe              start, or open the settings of the running copy
zuno.exe --try        beside the Windows taskbar, no keys taken
zuno.exe --install    copy to your programs, with a shortcut
zuno.exe --quit       end the running copy
zuno.exe --restore    bring the Windows taskbar back
zuno.exe --uninstall  remove the installed copy
zuno.exe --version    print the version
zuno.exe --help       show command-line options
```

The file is not signed, so Windows may warn about it the first time. To build it yourself, get [Rust](https://rustup.rs) and the
Visual Studio C++ build tools, and run `cargo build --release`; the program is then in `target\release`.

Settings, to-dos, desktop groups, screen time and the clipboard stash live in `%LOCALAPPDATA%\Zuno` (override with `ZUNO_HOME`);
`config.toml` can be edited by hand. Notes live in `Documents\zunonotes`. *Installed apps* in Windows also runs `--uninstall`.

Needs Windows 11 on x64. So far it has run on one build of Windows, 26300.

**Updates** come from inside. When there is a new version, the pill says so; a click shows what is new, and *Update now* brings
it. Zuno is back within a second or two, with a running timer still running. If the new version does not start, the old one takes its place
again. Nothing is installed without that click, and *Settings → About* has a switch to stop looking.

## What it costs

Release build measured on AMD Ryzen 5 3550H (Radeon Vega 8 Graphics + NVIDIA GeForce GTX 1650), 16 GB RAM (13.9 GB usable), Windows 11 Home Single Language build 26300 (x64), December 2026:

| | |
|---|---|
| Program file | 4.06 MB (`target\release\zuno.exe`, 4,254,720 bytes), single standalone binary |
| Idle working set (after background trim) | ~30.5 MB (~55.2 MB private) with Mac top bar, notch, dock, and desktop widgets |
| Startup / background memory trimming | Automatic heap + working-set + Direct2D/DXGI scratch cleanup after launch and every 90 s idle |
| Processor while idle | Low background wakeups (stats sampled every 2 s only while hardware islands are visible) |
| The guard process | ~0.2–0.3 MB working set (~2.1 MB private) |

The interface sleeps between events, and the Windows compositor drives animations at the display refresh rate without waking the UI thread. Background resource trimming automatically releases unused cached thumbnails, D2D/DXGI staging buffers, and cold working-set pages while panels are closed.

## Privacy

There is no telemetry and no account. Two things are on from the start and can be switched off in the settings: a few times a day
Zuno asks GitHub whether there is a new version (*Settings → About*), and when music plays it asks lrclib.net for synced lyrics by
title and artist (*Settings → Home panel → Song lyrics*). GitHub and lrclib.net see what they see of any web request. Everything
else talks to the network only once you switch it on:

| | |
|---|---|
| New versions | nothing about you or your computer, to [GitHub](https://github.com/karthi11040/Zuno/releases) |
| Song lyrics | track title and first artist name while playing, to [lrclib.net](https://lrclib.net) |
| Weather | what you type to find your town, then its coordinates, to [Open-Meteo](https://open-meteo.com) |
| GitHub activity | your public contributions page, once you enter a user name |
| Currency rates | daily rates for the base currency you choose, from [@fawazahmed0/currency-api](https://github.com/fawazahmed0/currency-api) on jsDelivr, while the Currency island is on the bar |
| Calendars | the `https://` `.ics` addresses you add |
| AI plan limits | the `https://` addresses you add, if any |

Login codes are found by looking at notifications on your computer, and stay there. Notes, screen time, desktop groups and the
clipboard list (pictures included) stay in folders on your computer and nowhere else. Clipboard history can be switched off under
*Settings → Privacy*, and skips what password managers mark as private. AI plan limits come from files Codex keeps on your
computer, from the status line of Claude Code (when connected in settings), or from your own local JSON files or `https://` URLs;
Zuno never signs in anywhere for them. The pictures of people in notifications come from the list of notifications Windows keeps.

## Limits from anywhere

*Settings → AI limits → Something else* takes the path of a JSON file or an `https://` address. Whatever can write this
can put a limit on the bar:

```json
{
  "name": "Budget",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` is a percentage unless there is an `of`. `resets_at` is a date or Unix seconds, `minutes` is how long the limit runs; both
may be left out. For several accounts, give a list of these, or `{"accounts": [...]}`. The file is read again every few minutes.

## Known limits

- Virtual desktops and Win+Tab stay with Windows.
- Night light and casting have no public interface, so those tiles open the page Windows has for them.
- While a program that runs as administrator is in front, Windows keeps its keys from normal programs, so the Windows key and
  Alt+Tab behave as usual there.
- Some parts have only been tested with made-up data, because the computer they were written on does not have the hardware:
  battery, laptop brightness, joining a Wi-Fi network.
- Not tried at all: touch screens, input method editors, games in exclusive full screen, ARM64.

## The code

| | |
|---|---|
| [`crates/motion`](crates/motion) | springs that can be interrupted at any moment |
| [`crates/shapes`](crates/shapes) | colours, palettes from a wallpaper, rectangles |
| [`crates/compose`](crates/compose) | glass, shadows, text and springs on the Windows compositor |
| [`crates/core`](crates/core) | everything decided without asking Windows; fully unit-tested |
| [`crates/platform`](crates/platform) | windows, sound, media, notifications, network, taskbar |
| [`crates/shell`](crates/shell) | the program |

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why. [CONTRIBUTING.md](CONTRIBUTING.md) says how to change it.

## Credits

Inspired by [https://github.com/fursonek/smooth](https://github.com/fursonek/smooth).

## Licence

The program is free software under the [GNU GPL, version 3](LICENSE). `motion`, `shapes` and `compose` can be used in anything, under
MIT or Apache 2.0. Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

Zuno is an independent project, not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
