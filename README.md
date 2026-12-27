# Neon Siege Breaker for VioletOS

Neon Siege Breaker is a portrait arcade brick breaker game. Break the brick formations, catch Reactor Cells and dodge enemy fire. The game runs offline and requests only audio output. The native code is in `apps/neon-siege-b`. This is the native VioletOS version of the [web game](https://github.com/padresb/breaker).

[Suggest a feature or report a bug](https://github.com/padresb/violetos-neon-siege-breaker/issues/new). GitHub issues are public. Include your wave and game version, and leave out any private information.

<p align="center">
  <img src="docs/screenshots/menu.png" width="29%" alt="The assembled neon brick wall and Start siege button">
  <img src="docs/screenshots/aim.png" width="29%" alt="Dotted bank shot at 50 degrees to the right">
  <img src="docs/screenshots/bloom.png" width="29%" alt="Wave 11 in progress">
</p>

## Version 1.0.2

The dotted guide follows your touch as you aim, even when you change direction just before releasing. Slide along the strip to move the paddle and ball together before serving. Once the ball is in play, the paddle responds faster to swipes and reversals.

The [1.0.2 release](https://github.com/padresb/violetos-neon-siege-breaker/releases/tag/v1.0.2) includes the VioletOS game `neon-siege-b-violet-aarch64.elf`. Save data stays on the device. See the [release notes](RELEASE-NOTES.md) and [third-party notices](THIRD-PARTY-NOTICES.txt).

## Play

- Slide along the lower strip to position the paddle before serving. Keep holding and drag up into the arena, or start there, to aim up to 60° left or right of vertical. The dots show wall bounces and the first impact against the current formation. Moving rows can shift before the ball reaches them.
- Lift to fire, or drag back onto the strip and lift to cancel. For a quick serve, tap a target in the arena or tap the strip to fire from that position at the displayed angle.
- In flight, slide on the strip for direct control or drag in the arena for relative control. Edge hits angle the rebound.
- In the official Violet Agent preview, hold the primary mouse button and drag to simulate a finger. Keep holding to steer, then release to lift your finger. Moving the pointer without pressing does not send a touch.
- Watch the weapon ports on gold Armored and green Pulse bricks. The muzzle charges for 0.65 seconds. Destroy the charging brick before it fires to cancel the shot. When moving bricks overlap, the front brick takes the first hit. A destroyed Dread Core fires five bolts.
- Catch Reactor Cells with the paddle. Each symbol identifies a different effect. Laser Battery fires automatically. Bolt Shield blocks bolts for up to 12 seconds or saves the last ball once.
- **Pause** saves the current run. Leaving the app pauses play. Returning to a moving ball starts a three-second countdown. **New game** asks for confirmation before ending an existing run. **Records** shows the top five completed scores and lifetime totals.
- **Settings** has separate switches and volume sliders for music and sound effects, plus Haptics, Left-handed and Extra effects. Turning off extra effects preserves firing warnings. VioletOS manages the default Home icon.
- Tap the info button for **Play**, **Bricks**, **Reactor Cells** and **About**. About contains the creator credit and a QR code for feedback.

## Build and test on Apple Silicon

Install Violet Agent in Applications and install the Xcode command-line tools. Run these commands from the repository root. The build uses the installed SDK, its offline Cargo registry and the checked-in art and music.

```sh
python3 -B build.py test -- --include-ignored --nocapture
python3 -B build.py phone
swift -module-cache-path .build/ModuleCache gallery.swift
```

The phone build verifies the ARM64 executable and embeds the manifest. Its output is `dist/neon-siege-b-aarch64.elf`. The repository name `violetos-neon-siege-breaker` maps to package ID `neon-siege-b` and display name **Neon Siege Breaker**. Use the official, unmodified Violet Agent for play checks. Open its phone preview, pause any existing game, then install the game locally using the same package ID to keep your save.

```sh
python3 -B "/Applications/Violet Agent.app/Contents/Resources/violet-runtime/tools/violet_emu.py" \
  ctl --support-dir "$HOME/Library/Application Support/Violet Agent" \
  apps install neon-siege-b "$PWD/dist/neon-siege-b-aarch64.elf" \
  --title "Neon Siege Breaker" --manifest "$PWD/apps/neon-siege-b/manifest.txt" --launch
```

Check **About** for the version. Try positioning the paddle, holding a shot, canceling, serving and steering with taps and drags. Pause and reopen the game to verify progress.

Tests cover the simulation, save recovery, touch input, rendering, sound and music. The suite includes 2,048 automated games, a touch-only run through the first two waves, rapid aiming checks against the first brick hit and a compatibility check using a synthetic 1.0.0 save. The optional gallery command converts the test captures in `checks` to PNGs.

## Saving progress

The release keeps the run, settings and scores in `/data/neon-siege-b/run`. It saves on meaningful changes, every ten seconds during play, at life and wave transitions and on pause. A single worker serializes disk writes. It synchronizes the replacement file before marking it successful, keeps the previous checkpoint in `run.bak` and retries failed writes with a delay. Menu browsing alone does not write a save.

If a checkpoint is damaged or missing, the game can restore the previous valid copy. Incompatible or unreadable saves are protected from replacement. If saving is disabled, keep the existing files and reopen the game with a compatible build. The current NSB2 session and game readers also accept NSB1 saves.

## Implementation

- `engine.rs` advances physics at 120 Hz. The row lookup filters collision candidates and shares the visible brick order with `arena.rs`. `engine/wave.rs` builds the opening waves and endless rotation. `engine/save.rs` stores the random generator, entity positions, velocities, timers, pending shots and score.
- `session.rs` handles gestures, navigation and statistics. `journal.rs` manages checkpoints. `main.rs` handles the app lifecycle and targets 60 frames per second during gameplay.
- `assembly.rs` animates the menu independently of gameplay. After the wall locks, only its animated region refreshes at 12.5 Hz. `hybrid.rs` draws the brick housings. `view.rs`, `arena.rs` and `art.rs` handle visual effects, gameplay and navigation.
- `sound.rs` mixes effects with the streaming decoder in `music.rs` off the main thread. The nine mono MP3s use 16 kHz at 32 kb/s. The first track repeats on wave 10. Music pauses outside play. Initial levels are 80% effects and 30% music. Legacy saves use their existing sound switch for both channels.

## Optional soundtrack conversion

The repository includes all artwork and music needed to build the game. To regenerate the phone soundtrack from the [web game's audio files](https://github.com/padresb/breaker/tree/main/assets), install FFmpeg and run `sh pack-music.sh /path/to/web/assets` from the repository root.

## License

The original game code and build scripts are available under the [MIT License](LICENSE). Artwork, music, screenshots and branding are [covered separately](ASSETS.md). See [third-party notices](THIRD-PARTY-NOTICES.txt) for dependency licenses and source links.
