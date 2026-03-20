# checki

A command-line website availability checker written in Rust. Repeatedly loads a URL until N consecutive successes are recorded, then alerts you via sound, desktop notification, and/or email.

## Features

- **TUI dashboard** — live-updating terminal UI with progress bar, results table, and stats (`--tui`)
- **Runtime settings** — change delay, timeout, count, search text, sound, notifications, and email while the TUI is running (press `s`)
- **In-TUI sound** — alert beep plays in the background without leaving the dashboard
- **Pure Rust beep** — generates an 800Hz beep pattern with no external audio files
- **Configurable CLI** — count, timeout, delay, and more via flags
- **Content search** — require specific text in the response body (`--search`)
- **Colored output** — green/red pass/fail indicators, styled headers and stats
- **Response time statistics** — min, max, and average displayed after completion
- **Error categorization** — DNS failure, connection refused, TLS/SSL error, timeout, unexpected status, response too small
- **Desktop notifications** — via `notify-send` on Linux
- **Email notifications** — Gmail SMTP via `--email` flag
- **Log to file** — append timestamped results with `--log`
- **Graceful Ctrl+C** — stops sound playback, still sends notifications

## Installation

```sh
cargo install --path .
```

The binary will be at `~/.cargo/bin/checki`.

### System dependencies (optional)

```sh
# Sound playback (at least one of these — most Linux systems have one already)
# paplay (PulseAudio), aplay (ALSA), or pw-play (PipeWire)
sudo apt install pulseaudio-utils   # for paplay
sudo apt install alsa-utils          # for aplay

# Desktop notifications
sudo apt install libnotify-bin
```

## Usage

```
checki [OPTIONS] [URL]
```

If URL is omitted, you'll be prompted interactively.

### Options

| Flag | Description | Default |
|------|-------------|---------|
| `--tui` | Launch the TUI dashboard | — |
| `-c, --count <N>` | Consecutive successes required | `5` |
| `-t, --timeout <SECS>` | Timeout per request in seconds | `5` |
| `-d, --delay <SECS>` | Delay between requests in seconds | `30` |
| `-s, --search <TEXT>` | Require this text in the response body | — |
| `--no-sound` | Disable alert sound | — |
| `--no-notify` | Disable desktop notification | — |
| `--email <ADDR>` | Send email notification to this address | — |
| `--log <FILE>` | Append results to a log file | — |

### Examples

```sh
# Basic check with defaults (5 consecutive, 30s delay)
checki https://example.com

# TUI dashboard mode
checki --tui https://example.com

# Quick check: 2 successes, 5s delay, silent
checki -c 2 -d 5 --no-sound --no-notify https://example.com

# Verify specific content exists on the page
checki --search "Welcome" https://example.com

# Log results to a file
checki --log /var/log/site-checks.log https://example.com

# Send email on success
checki --email you@example.com https://example.com
```

### CLI output

```
checki — https://example.com
Requirement   : 5 successful loads, each within 5s
────────────────────────────────────────────────────────────
  [✓] Attempt 1  (1/5 consecutive)  HTTP 200  (0.42s)
  [✓] Attempt 2  (2/5 consecutive)  HTTP 200  (0.38s)
  [✓] Attempt 3  (3/5 consecutive)  HTTP 200  (0.41s)
  [✓] Attempt 4  (4/5 consecutive)  HTTP 200  (0.39s)
  [✓] Attempt 5  (5/5 consecutive)  HTTP 200  (0.40s)
────────────────────────────────────────────────────────────
Statistics:
  Min: 0.38s  Max: 0.42s  Avg: 0.40s
  Total attempts: 5  Passed: 5/5
  Result : HEALTHY
```

## TUI mode

Launch with `--tui` for a full terminal dashboard:

```
┌─────────────────────────────────────────────────────────────┐
│  checki   https://example.com                  Done         │
│  count=5  timeout=5s                                        │
├──────────────────── Progress ────────────────────────────────┤
│  ████████████████████████████████████████  5/5 consecutive  │
├──────────────────── Results ─────────────────────────────────┤
│  #   Time      Status   Label          Response  Consecutive│
│  1   14:30:01  [OK]     HTTP 200       0.42s     1/5        │
│  2   14:30:31  [OK]     HTTP 200       0.38s     2/5        │
│  3   14:31:01  [OK]     HTTP 200       0.41s     3/5        │
│  4   14:31:31  [OK]     HTTP 200       0.39s     4/5        │
│  5   14:32:01  [OK]     HTTP 200       0.40s     5/5        │
├──────────────────── Statistics ──────────────────────────────┤
│  Min: 0.38s  Max: 0.42s  Avg: 0.40s                        │
│  Attempts: 5  Passed: 5/5                                   │
│  Playing alert — press [x] to stop                          │
├─────────────────────────────────────────────────────────────┤
│  [q] Quit  [s] Settings  [↑/↓] Scroll  [x] Stop Sound     │
└─────────────────────────────────────────────────────────────┘
```

### TUI keybindings

| Key | Action |
|-----|--------|
| `q` / `Esc` | Quit |
| `s` | Open/close settings panel |
| `x` | Stop sound playback |
| `↑` / `k` | Scroll results up |
| `↓` / `j` | Scroll results down |
| `Ctrl+C` | Interrupt and quit |

### Settings panel

Press `s` during TUI mode to open the settings overlay. All parameters can be changed at runtime — changes take effect on the next check iteration.

```
┌──────── Settings (Enter=edit, Esc=close) ────────┐
│  ▸ Delay (s)       3.0                          │
│    Timeout (s)     5                              │
│    Count           5                              │
│    Search text                                    │
│    Sound           ON                             │
│    Notify          ON                             │
│    Email                                          │
└──────────────────────────────────────────────────-┘
```

| Key (in settings) | Action |
|--------------------|--------|
| `↑` / `k` | Move focus up |
| `↓` / `j` | Move focus down |
| `Enter` / `Space` | Edit value (or toggle for Sound/Notify) |
| `Enter` (while editing) | Commit change |
| `Esc` (while editing) | Cancel edit |
| `Backspace` | Delete character |
| `s` / `Esc` (not editing) | Close settings |

### In-TUI sound

When checks complete, an 800Hz beep pattern plays in the background while the dashboard stays active. Press `x` to stop, or `q` to quit (which also stops the sound). The beep is generated purely in Rust and played through your system audio player (`paplay`, `aplay`, or `pw-play`).

## Project structure

```
src/
  main.rs          Entry point — CLI vs TUI mode dispatch
  cli.rs           CLI argument parsing (clap) and URL input
  checker.rs       HTTP checking, error categorization, statistics
  settings.rs      Shared settings (Arc<Mutex<Settings>>)
  alert/
    mod.rs         Shared helpers
    sound.rs       Pure Rust beep generation (WAV) and playback
    notify.rs      Desktop notifications via notify-send
    email.rs       Email notifications via Gmail SMTP
    log.rs         Log file appending
  tui/
    mod.rs         Terminal setup and main TUI loop
    app.rs         TUI application state and sound management
    event.rs       Crossterm event polling
    settings.rs    Settings editor (overlay UI logic)
    ui.rs          Widget layout and rendering
```

## Email setup

To use `--email`, create a `.env` file from the template:

```sh
cp .env.example .env
```

Then fill in your Gmail credentials. You need a [Gmail App Password](https://myaccount.google.com/security) (not your regular password):

```
SENDER_EMAIL=your_gmail_address@gmail.com
SENDER_PASSWORD=xxxx xxxx xxxx xxxx
```

## Log format

When using `--log`, each run appends one line:

```
2026-03-20 14:30:00 | HEALTHY | https://example.com | 5/5 | avg=0.40s
```
