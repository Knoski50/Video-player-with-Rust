# Alara

[Download the latest Windows x64 release](https://github.com/Knoski50/Video-player-with-Rust/releases/latest) · [Changelog](CHANGELOG.md) · [Shortcuts](SHORTCUTS.md)

Alara is a local-first desktop media player written in Rust. It uses egui for the interface and libmpv with FFmpeg for playback.

## Run on Windows x64

Choose one Windows package from [Releases](https://github.com/Knoski50/Video-player-with-Rust/releases/latest).

- **Alara-Setup.exe** installs for the current user without administrator access. Select optional downloads, a desktop shortcut or Open with registration during setup. Windows keeps your existing default apps. Run a newer installer in the same location to upgrade. Uninstall from Windows Settings → Apps.
- **Alara-Windows-x64.zip** is portable. Extract the entire ZIP to a writable folder and run `alara.exe`. Keep the DLLs next to the executable. Extract future versions into the same folder with Alara closed.
- **SHA256SUMS.txt** contains release checksums. Compare a download using `Get-FileHash .\Alara-Setup.exe -Algorithm SHA256` in PowerShell. These builds are unsigned.

Drag the empty top strip to move or snap the window, double-click it to maximize or restore, and drag any edge to resize. Double-click the video to toggle fullscreen.

Drop files onto the window or use **Open**. Both packages support the same extension manager. The default installer choices leave optional downloads and update checks off.

Playback settings, window geometry, shortcuts, and the latest 40 media entries live in `alara.json` beside the executable. Alara imports an existing `still-player.json` in the same folder when it first runs without its own settings file. The `screenshots` folder is created there on first capture. You can also open media from the command line with `alara.exe "D:\Media\clip.mkv"`.

### Launch screen

After reading window and startup preferences, Windows displays the home screen logo and Midnight wallpaper in a rounded window while graphics and playback initialize in parallel. The logo stays in place as home controls fade in over roughly 200 ms. When opening media directly, the same scene fades into playback. Disable **Settings → Playback → Show logo while starting** to skip the mark. Existing startup preferences carry over. The libmpv client initializes on a worker and the window thread attaches its OpenGL context.

### Motion

Enable **Settings → Playback → Reduce motion** for instant transitions. Alara also checks Windows Animation effects at launch and when the window regains focus. Either preference can disable motion. The static startup logo has its own switch.

### Playback controls

The video spans the window beneath floating glass controls. Move the pointer to reveal them. Seeking with Left or Right (5 seconds) or Ctrl+Left or Ctrl+Right (30 seconds) shows a fading badge without waking the timeline. The controls begin fading after 2.5 seconds of inactivity and stay visible while you scrub or use an open menu. Turn this off under **Settings → Playback → Auto-hide playback controls**.

The middle circles play or pause and seek 10 seconds in either direction. The existing seek shortcuts still use their original intervals. Drag the thin timeline to scrub, use the slider in the upper-right volume capsule, or click its speaker icon to mute. The lower-right capsule opens subtitles, audio tracks, playback speed, and fullscreen. Right-click the video for previous or next file, stop, frame stepping, aspect ratio, and screenshots.

### Play media

Open files or a folder to start a new playlist. **Playlist → Add files** appends to the current queue. Folder loading scans one level in alphabetical order. Select a row to play it, or use its × button to remove it. **Repeat** offers Off, One, and All. **Shuffle** avoids playing an item twice in a pass through the queue. **Open → Recently played** reopens earlier files. Resume remembers meaningful positions and starts completed files from the beginning.

The player accepts libmpv-supported local media, including MP4, MKV, AVI, MOV, WebM, WMV, MPEG, TS, FLV, MP3, AAC, WAV, FLAC, and Ogg. FFmpeg provides H.264, HEVC, AV1, VP8, and VP9 decoding. Playback resolution and hardware decoding depend on the decoder, GPU driver, and video characteristics.

Use **Audio tracks** and **Subtitles** for track selection. The **Subtitles** menu also accepts an external subtitle file. You can also drop a subtitle onto an active video. Same-basename subtitles in the media folder are detected automatically. Supported subtitle formats include SRT, ASS, SSA, and WebVTT. **Settings** contains audio delay, subtitle delay, subtitle size and position, aspect ratio, volume amplification up to 200%, and hardware-decoding controls. The right-click menu contains frame stepping. See [Keyboard shortcuts](SHORTCUTS.md).

## Alara menu

Click the A in the upper left. The menu slides back up after 2.5 seconds of inactivity. The gear opens Settings below it. Press Esc to close a menu. Volume keys and the volume slider display a percentage.

- **Loop** cycles Off, One and All. **A–B loop** sets the first point, then the second, then clears both.
- **Record clip** marks a starting timestamp in a local file. Choose **Stop and save recording** at a later timestamp. Keep Alara open while FFmpeg saves an MP4 video or FLAC audio file in the recordings folder beside settings. The clip follows source timestamps, so seeking changes the interval. Player effects, overlays and external tracks are excluded. Stop the recording before quitting.
- **Set frame as wallpaper** on Windows sets the current video frame as a static desktop background. Alara keeps Alara-wallpaper.png beside settings. Other systems save the frame only.
- **A → Sleep mode** opens a picker. Select a minute bubble to pause playback when the timer expires, **Current media** to stop before the next item or repeat, or **Off** to cancel. The timer does not suspend Windows.
- **Volume** appears with windowed controls. In fullscreen, use the wheel, volume keys or mute to briefly reveal it. These actions leave a hidden timeline hidden.
- **Sound visualization** works with audio and video. The video overlay adds processing and can increase CPU use. Choose spectrum bars, waveform, spectrogram or Off. Processing runs only while selected and resets on file change. **Stereo mode** selects original, mono, either channel or swapped channels.
- **N** advances to the next playlist item. When holding the last frame, click Play or press Space to replay from zero. Seek back first to resume at your chosen position.
- **End** stops playback and leaves the queue intact. Press it again to restart the first item from zero. Press comma or period to step back or forward one frame. These keys can be reassigned in Settings under Shortcuts.

## Sound

Open **Settings → Sound** during playback. No additional sound filters run by default. Bypass retains your adjustments. Reset sound restores the defaults. Lower the preamp if you hear clipping, especially with two-pass processing or volume above 100%. The peak limiter works inside the effects chain, before player volume.

- **Equalizer** has 20 Alara presets, a preamp, two-pass mode and ten bands from 60 Hz to 16 kHz. Selecting a preset also sets the preamp. Adjusting a band enables the EQ.
- **Dynamics** offers ReplayGain by track or album for tagged sources, dynamic normalization and a compressor with peak or RMS detection, knee, threshold, ratio, attack, release and makeup gain.
- **Tone** adjusts pitch independently of speed, bass and high-pass and low-pass cutoffs. A zero cutoff disables that filter.
- **Space** controls channel routing, balance, stereo width, headphones, widening, rotation, center cancellation, room reflections, echo, chorus, phaser and tremolo. Center cancellation also removes other centered sounds. Room reflections use short echoes. Stereo effects can downmix surround audio.
- **Output** selects an available device for this session. Playback settings include pitch correction when changing speed.

Audio changes take effect after a brief pause in adjustment. Some effects add latency or change sample rate. Bypass them to compare.

## Video and tools

**Video** includes color adjustments, grayscale, zoom, rotation, deinterlacing, crop, sharpen, denoise, mirror, flip, negative and sepia. CPU filters can increase power use. Reset video clears them. **Playback** includes subtitle speed, bold, color and background for compatible text subtitles.

**Tools** offers external audio, a sleep timer that pauses playback, frame stepping, chapter navigation, time jumps, A–B looping, persistent local bookmarks and track information. Set A while playing, then set B later in the same file. Clear cancels the loop. Save playlist writes local paths in the playlists folder. Open UTF-8 M3U or M3U8 files like media. Playlists must contain supported local files. URLs and nested playlists are excluded.

**Convert / export** runs FFmpeg on the original local file in a background worker. Select MP4, MKV, MP3, FLAC or WAV. Set both loop points first to export a segment. MKV copies streams so clip boundaries depend on keyframes. Other formats re-encode. Player effects are excluded. Keep the player open and check the exports folder beside settings. Windows includes ffmpeg.exe. Linux uses ffmpeg on PATH.

## Windows integration and mini-player

Use **A → Picture in picture** while a video is playing. The same player stays above other windows with a compact seek bar and transport controls. Use Restore or Esc to return. **Library** on the home screen and in Playlist shows up to 40 recent files. Visible video thumbnails are decoded on demand and kept in memory while the panel is open.

Taskbar progress and thumbnail buttons are available when the Windows shell supports them. **Settings → Windows** controls the following options.

- Enable system media controls for media keys, supported headsets and Windows playback panels. By default, the title is Alara. Turning off **Hide media information** allows filenames and video previews or cover art to appear, including on the lock screen. Windows controls which information it displays.
- Keep the display awake while a video plays. Pausing or stopping releases the request. Optional disconnect detection uses the selected device or, in automatic mode, common English headset names. A device that stays listed may not trigger a pause.
- Add or remove **Play with Alara** and **Add to Alara playlist** for audio and video files. Double-clicking an associated local video or audio file, using **Open with**, or choosing **Play with Alara** sends the file to a running player from the same installation. Alara keeps the playlist, adds missing items, and plays the first selected file. **Add to Alara playlist** queues files without interrupting playback. If no responsive player is available, Alara opens normally. Windows 11 may require **Show more options**. Portable users and users who upgraded from an older installer should remove the commands before deleting or moving the folder. The v0.3 installer removes its commands during uninstall.

## Optional Windows components

Use **Settings → Extensions** to install or remove a component. The manager checks SHA-256 before extracting downloads from the official Whisper.cpp GitHub release, Hugging Face, Python.org and PyPI. Typical setup needs Windows 10 or 11 x64 with Windows PowerShell and curl. Keep the player open until processing finishes.

For an offline install, download **Alara-AI-Captions.zip** or **Alara-Torrent-Extension.zip** from the matching GitHub release. Verify the checksum, close Alara and extract into the directory containing `alara.exe` (normally `%LOCALAPPDATA%\Programs\Alara`). Merge the components folder. Start Alara and check Extensions. The packs contain the engine with Base and a self-contained Python environment respectively. No system Python or pip is needed.

**Updates** are opt-in. Open **Settings → Extensions → Check now**, then **Update and restart**. This downloads the latest stable Windows package from GitHub, checks its SHA-256 against GitHub release metadata, closes Alara, replaces application files and reopens the player. Both installed and portable copies need a writable application folder. Close other copies first. Settings, captions and optional components are preserved. The installed version shown in Windows Apps may still reflect the original installer. Releases are unsigned. Versions through 0.2.2 need one manual upgrade.

### Nearby videos and playback end

**Playlist → Choose file** lists videos in the current local folder, falling back to the first queued or most recent file. Click a row to play or **+** to queue. Only visible rows request thumbnail decoding, one at a time. The player discards the preview cache when the pane closes. Use **Browse elsewhere** for other locations. With no folder history, Choose file opens the file dialog.

**Settings → Playback → Pause on the last video frame** leaves the video loaded and seekable. It takes precedence over automatic advance and repeat. Choose Next to continue to the next video.

### Subtitle picker

Open **Subtitles** to scan for local files without leaving playback. The menu includes embedded tracks, completed Auto CC results for the same source file, and matching filenames beside the video such as `Film.en.srt`. It also lists subtitles in nearby `Subs`, `Subtitles`, `Captions` and movie-named folders up to four levels deep, including language-only files. For `BDMV/STREAM` video files, Alara also checks the disc root. Shared subtitle folders can include other movies, so check the relative path before selecting. Reopen the menu to refresh or choose **Browse elsewhere** for a different location.

### Auto CC

1. Click **CC** in the bottom-right controls during playback. If prompted, use **Quick install** under **Settings → Extensions** to install Whisper.cpp and Base. Tiny is optional. You can also choose Tiny, Small or Medium and enable English translation.
2. The glowing button means Auto CC is on for this and future local files, including after restart. Click again to stop. Alara processes the selected internal audio track locally on CPU. Long files start near the playhead, continue to the end and then fill in earlier sections. Processing takes time. Switching files cancels unfinished work.
3. Choose **Show SRT and VTT files** in Extensions to copy completed subtitles such as `Night Train.base.srt`. Separate cache folders distinguish files, tracks, models and translation modes. Review transcripts for errors.
4. To clear the cache, stop Auto CC or wait for completion, then confirm **Settings → Extensions → Delete all generated subtitles**. This turns off Auto CC. Copies outside the cache are unaffected.

Scroll over the video to adjust volume in 5% steps from 0% to 200%.

No speech or media is sent for transcription. Uninstalling leaves user settings, caption files and exported media in place. Delete those manually if you no longer want them.

### BitTorrent

Select **Install** next to BitTorrent, then **Open**. Alternatively, open **Stream Torrent.cmd**, choose a local .torrent file, select the media if prompted and review the sharing notice. The companion requests pieces near playback, then serves verified ranges over a random loopback port in a separate Alara window. Allow enough temporary space for the selected file. Availability depends on peers and buffering can take time. Only use media you have permission to share.

**Privacy** Peers can see your IP and the client uploads pieces. Pausing or stopping playback leaves the companion active. Close the new player window to stop the companion and clean up temporary files. Unexpected termination may leave temporary data. Local peer discovery, UPnP, NAT-PMP and web seeds are disabled. Magnet links and general network playback are unsupported.

## Scope

This build covers common local playback, audio processing, picture adjustments and export. It does not implement every VLC feature. Disc menus, capture devices, screen recording, third-party VLC plugins and some advanced effect modules remain outside this build. No radio or LAN browsing is included.

## Build

Install the current stable Rust toolchain. The bundled lockfile pins Rust dependencies. The runtime uses the libmpv 2.x client API and the `loadfile` form supported by mpv 0.38 and newer.

### Windows build and package

Install MinGW-w64 GCC and binutils (including `windres`) and put the toolchain’s `bin` directory on PATH. Install the Rust GNU target, then pass the path to the extracted portable release as the runtime directory. The script verifies its DLLs against the runtime manifest and stages a fresh executable with its licenses and DLLs.

```powershell
rustup target add x86_64-pc-windows-gnu
.\build-windows.ps1 -RuntimeDirectory C:\Downloads\Alara -OutputDirectory .\dist
```

The Windows CI job uses Inno Setup 6 with `installer/Alara.iss`. The packaging and installation tests in `installer/package.ps1` run on a disposable Windows runner.

To build the executable alone, run `cargo build --release --locked --target x86_64-pc-windows-gnu`. Keep `libmpv-2.dll` and its dependency DLLs beside the new executable before running it. The release uses MSYS2's UCRT64 libmpv and FFmpeg binary packages. See [Third-party notices](THIRD-PARTY.md) for versions, source and licenses. The runtime directory also needs ucrt64/bin/ffmpeg.exe from the pinned MSYS2 FFmpeg package. Runtime DLLs can be reconstructed from the packages listed in the manifest.

### Linux development and verification

Install `libmpv2` (or your distribution's equivalent), OpenGL and X11 libraries, an audio output, and Zenity for the file chooser. For Debian 13 the core packages are `libmpv2 libgl1 libxkbcommon-x11-0 zenity`. Run the release on an X11 display.

```sh
cargo check --locked
cargo build --release --locked
./target/release/alara /path/to/a/video.mp4
```

Set `ALARA_SETTINGS` to an absolute JSON path to use a different settings location. Set `ALARA_MPV_LOG=1` to enable libmpv diagnostic output on a console.

## Implementation

- `mpv.rs` owns libmpv's client handle. Playback requests use asynchronous commands. Observed properties update the controls without synchronous decoder calls.
- `video.rs` owns libmpv's render context on the OpenGL thread. libmpv renders the full video area beneath the interface. Opening the playlist leaves the video viewport in place. Normal presentation does not read video frames into application memory.
- `app.rs` manages playback state, the queue, and persistence. `ui.rs` lays out playback controls and menus. `glass.rs` paints their capsule surfaces, gradients, shadows, icons and sliders using egui geometry. `hotkeys.rs`, `preferences.rs`, and `files.rs` handle bindings, JSON settings, and file selection.
- Windows uses the system OpenGL driver and a native file picker. libmpv selects compatible decoding backends and can fall back to software. Hardware decode paths that require copy-back may transfer frames via system memory.
- File selection passes validated filesystem paths. libmpv's script loading, online helpers, and external media references are disabled. FFmpeg's demuxer protocol allowlist restricts it to file, crypto, and data. The application contains no account, telemetry, or update services.
- The interface sleeps when idle and wakes on input or libmpv updates. The release profile enables thin LTO and strips symbols.

See [Verification and limitations](PERFORMANCE.md) for measured results.

The editable logo and flattened PNG are in `assets/`, alongside the multi-resolution ICO. The portable package includes these assets in `brand/`.
