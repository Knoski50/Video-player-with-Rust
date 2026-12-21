# Changelog

## v0.3.4

- Opening a local video or audio file from Explorer now switches the running Alara player to that file and keeps the current playlist. The forwarding process exits before loading the playback engine.
- Opening a file already in the playlist selects it without adding another copy. **Add to Alara playlist** still queues files without interrupting playback.

## v0.3.3

- Startup uses the same Midnight wallpaper, silver Alara logo, and rounded corners as the home screen.
- The logo stays in place while controls fade in over roughly 200 ms. Windows opening effects are suppressed during the handoff.
- The existing startup logo and reduced motion preferences still apply.

## v0.3.2

- Windows now draws the Alara logo before graphics setup. Playback initialization runs in parallel, with no minimum splash time.
- Seek with **Left / Right** (5 seconds) or **Ctrl + Left / Right** (30 seconds). Brief shortcut feedback leaves the hidden timeline alone, even when paused.
- Press **N** for the next playlist item. Reassign it under **Settings → Shortcuts**.
- While holding the last frame, click **Play** or press **Space** to replay. Seeking back first lets you resume from that point.

## v0.3.1

- Volume keys, mute and mouse-wheel volume changes now fade in the volume indicator without revealing the timeline. In fullscreen the slider stays hidden until you use one of these controls.
- Click **A → Sleep mode** to pause after 5–180 minutes, stop after **Current media** even with repeat enabled, or choose **Off**. This affects playback only.
- Sound visualizations now work over video. Enabling one adds video processing and can increase CPU use. Choose **Off** to restore normal decoding.
- Find Auto CC under the glowing **CC** toggle in the bottom-right playback controls.

## v0.3.0

- Use **A → Picture in picture** for a compact always-on-top player. Click Restore or press Esc to return.
- Open **Library** on the home screen or in Playlist for recent files with previews and resume times. Existing history and per-video behavior are unchanged.
- Hover over Alara in the Windows taskbar for previous, play/pause and next controls. The taskbar shows playback progress.
- Enable **Settings → Windows → Show in Windows media controls** for supported media keys and headset buttons. Media information is hidden by default. Unhiding it can expose filenames and artwork on the lock screen.
- Alara can keep the display awake during video playback and optionally pause when a recognized audio device disappears.
- Under **Settings → Windows**, add or remove File Explorer commands for playing and queueing media. Windows 11 may list them under Show more options. The installer can also register Alara in Default apps without changing your choices.
- Update from **Settings → Extensions** or get the installer or portable ZIP. Windows binaries are unsigned.

## v0.2.5

- Hover over an arrow in a menu to see its choices alongside the parent. The right-click menu now includes audio devices, stereo mode and audio visualizations. Turn off **Settings → Playback → Open submenus on hover** for click-only navigation.

- Fixed the stale title, timeline and controls on the home screen after playback ends and the playlist is emptied.
- Enable **Settings → Playback → Pause on the last video frame** to keep the final frame visible and seek back. This pauses automatic playlist advancement and repeat until you continue manually.
- **Playlist → Choose file** lists nearby videos with on-demand thumbnails. Select a row to play or use **+** to queue. **Browse elsewhere** still supports multiple files.
- Smoothed the metallic A in the top-left menu at small sizes.
- Windows binaries remain unsigned.

## v0.2.4

- A frameless window with fading minimize, maximize and close buttons. Drag the empty top strip to move or snap, double-click to maximize or restore, and drag the edges to resize.
- A midnight home screen with a cached gradient, silver logo and shortcuts for recent media. Video playback keeps the full window.
- Whisper Base is the default for Quick install, the optional Windows installer task and Alara-AI-Captions.zip. Tiny is optional. Selecting Install for any model also installs the engine when needed.
- Existing users can choose **Settings → Extensions → Base → Use** and remove Tiny if desired. Windows binaries are unsigned.

## v0.2.3

- Update from **Settings → Extensions → Check now → Update and restart**. Optional launch checks only notify you.
- Installed and portable Windows copies download and verify the release in the background. Alara restarts without an installer wizard. Close other copies first and keep Alara open while downloading.
- Upgrade from v0.2.2 or earlier manually once. Windows builds remain unsigned.

## v0.2.2

- Open **Subtitles** during playback to choose embedded tracks, matching files and previously generated Auto CC captions directly in Alara.
- Alara scans local subtitle folders in the background, including nested Subs and Subtitles folders and the disc root for BDMV/STREAM videos. Language-only filenames and paired VobSub files are supported.
- Reopen the menu to refresh. **Browse elsewhere** remains available for files outside these folders.
- Windows installer and portable builds are unsigned.

## v0.2.1

- Scroll over the video to change volume in 5% steps. Menus, settings and the playlist keep their own scrolling.
- Click **Auto CC** to start local transcription immediately. The button glows while enabled and stays enabled for subsequent local videos, even after restarting Alara. Click again to stop. First use requires the optional Whisper engine and a model.
- Longer videos get captions in sections, starting near the current position. Results appear as processing finishes. Switching files stops unfinished work.
- Captions now use names like `Night Train.tiny.srt` and `Night Train.tiny.vtt`. Use **Settings → Extensions → Delete all generated subtitles** to clear the cache and switch Auto CC off.
- Install **Alara-Setup.exe** or extract **Alara-Windows-x64.zip**. Both Windows builds are unsigned.

## v0.2.0

- Install with **Alara-Setup.exe** or extract the portable **Alara-Windows-x64.zip**. Both builds are unsigned. The installer offers a desktop shortcut and Open with registration.
- Use **Settings → Extensions** for optional components and opt-in update checks.
- Use **Subtitles → Auto CC** to transcribe local files or translate speech to English. Captions attach after processing. The player saves SRT and VTT copies.
- Download **Alara-AI-Captions.zip** or **Alara-Torrent-Extension.zip** for offline installation. Extract beside alara.exe. Torrent playback shares pieces and exposes your IP to peers until you close the stream window.
- See the [setup guide](https://github.com/Knoski50/Video-player-with-Rust/blob/v0.2.0/README.md) for instructions and the [runtime manifest](https://github.com/Knoski50/Video-player-with-Rust/blob/v0.2.0/licenses/Windows-runtime.json) for corresponding MSYS2 source downloads.

## v0.1.0

First public Alara release for Windows x64.

- Play local media in a Rust desktop player with libmpv, FFmpeg, hardware decoding where available, floating controls and reduced motion.
- Use the A menu for repeat, A–B looping, clip recording, wallpaper frames, stereo output and three music visualizations.
- Tune sound with a ten-band equalizer, 20 presets, dynamics, pitch, stereo and spatial effects.
- Adjust video and subtitles, add external audio, save playlists and bookmarks, step through frames and convert local media.
- Stream a .torrent file with the optional Python companion. Peers can see your IP address and receive pieces until the player window closes.

### Installation and limitations

Extract the entire Windows ZIP and run `alara.exe` from a writable folder. Keep the DLLs beside the executable. The build is unsigned. The optional torrent launcher requires the separate setup in README.md.

The Windows release was cross-compiled and its runtime dependencies checked. Playback and interaction tests ran on Linux. Native Windows playback, wallpaper changes, GPU behavior and public torrent swarms remain unverified.

The GPL source for Alara is in this tag. The matching MSYS2 source packages and their direct download URLs are listed in [the runtime manifest](https://github.com/Knoski50/Video-player-with-Rust/blob/v0.1.0/licenses/Windows-runtime.json).
