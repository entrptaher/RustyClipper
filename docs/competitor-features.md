# Mac compression apps: full feature list

For the current BloodyClipper comparison, newly identified competitors and release priorities, see the [competitive review](competitive-review.md).

Research date: 2026-12-26. Apps: Clop, GetCompress, Smol, SqueezeBar, Dinky, Froshiki.

**How each app was studied.** No app was installed or run.

| App | Evidence | Confidence |
|---|---|---|
| Clop | Public source at 3.5.0, website, live changelog to 3.8.11 | High. The public source is older than the release. |
| SqueezeBar | Full source, 2.0.0 | High |
| Dinky | Full source and docs, 2.18.0 | High |
| GetCompress | Website, docs, open-source extensions | Medium. The app is closed source. |
| Smol | Website, help pages, its own comparison pages | Medium. The app is closed source. |
| Froshiki | App Store page, website, blog | Medium. The app is closed source. |

"Not documented" means that no source mentions the feature. It does not prove that the feature is absent.

---

## 1. Comparison

### Price and platform

| | Clop | GetCompress | Smol | SqueezeBar | Dinky | Froshiki |
|---|---|---|---|---|---|---|
| Price | Free tier; €15 lifetime | $39 lifetime ($19 offer to Jan 1) | $29 lifetime | Free | Free | Free tier; $12.99 Pro, one payment |
| Free limit | 5 per session for most features | No trial documented; 14-day refund | No trial; 14-day refund | None | None | 10 files per day |
| Licence | GPLv3 (public commits paused) | Closed; extensions are open | Closed | GPLv3 | MIT | Closed |
| macOS | 14+ | 11+ (Intel: 10.15+) | 13+ (Intel: 14+) | 26+ | 15+ | 14+ |
| Intel Mac | Yes | Yes | Yes | Not checked | No | Not documented |
| Other systems | No | Windows, Linux | No | Windows 11 | No | No |
| Notarized | Not checked | Not checked | Yes | No (first launch can be blocked) | No | App Store |

### Input and output

| | Clop | GetCompress | Smol | SqueezeBar | Dinky | Froshiki |
|---|---|---|---|---|---|---|
| Compress on copy, no key press | **Yes** | **Yes** | Conflicting claims (1) | No | No | Not documented |
| Clipboard compress on command | `Ctrl-Shift-C` | Not documented | Yes | Yes, `⌘V` | Yes, `⌘⇧V` | Not documented |
| Result goes back to clipboard | Yes | Yes | Yes | Images: yes. Files: manual copy | Manual `⌘C` | Manual `⌘C` |
| Copied **video** file is accepted | Yes, off by default (2) | Yes, with a media type filter | Not documented | Yes, saves a file | Yes, saves a file | Not documented |
| Floating drop zone | Yes, also at the cursor | Yes | No | Yes, "DropBall" | Yes, off by default | No |
| Menu bar | Menu | Not documented | Drop target and results | Drop target and full panel | Panel with results | Drop target and results |
| Drag result out | Yes | Yes | Not documented | No (none in source) | Yes | Yes |
| Watched folders | Many, per type | Many, preset per folder | Many, preset per folder | One | One global, plus one per preset | Not documented |
| Compress from URL | Yes | Not documented | Not documented | No | Yes, 500 MB maximum | Not documented |
| Finder right-click | Yes | Yes | Yes | Yes | Yes | Not documented |

(1) The Smol homepage says that Smol replaces a copied screenshot. The Smol comparison page says that clipboard compression is "an explicit action". Test this before you buy.

(2) See "The video clipboard question" in section 2.

### Media

| | Clop | GetCompress | Smol | SqueezeBar | Dinky | Froshiki |
|---|---|---|---|---|---|---|
| Images | Yes | Yes | Yes | Yes | Yes | Yes |
| Video | Yes | Yes | Yes | Yes | Yes | Yes |
| PDF | Yes | Yes | Yes | Yes | Yes | Yes |
| Audio files | Yes | Audio export from video | Yes | Yes | Yes | Yes |
| Animated GIF input | Yes | Yes, with trim | GIF is supported; animation not checked | Yes | First frame only | Not supported |
| Video to GIF | Yes | Yes | No | Yes | No | Not documented |
| AV1 video output | Yes | Yes | Not documented | No | No | No |
| JPEG XL output | Yes | Not documented | No | No | No | No |
| Office files, tables, fonts | No | No | **Yes** | No | No | No |
| AI upscale | No | No | **2×, 3×, 4×** | No | No | No |
| OCR on scans | No | No | No | No | **Yes** | No |

### Controls and automation

| | Clop | GetCompress | Smol | SqueezeBar | Dinky | Froshiki |
|---|---|---|---|---|---|---|
| Target file size | All 4 types | Video | Images, 4 to 4096 KB | Yes | Images, video, PDF | Not documented |
| Crop | Image, video, PDF | Not documented | Not documented | No | No | Not documented |
| Trim | No | **Video and GIF** | No | No | No | Not documented |
| Video speed change | **Yes** | Not documented | No | No | No | Not documented |
| Watermark | **Yes** | Not documented | Not documented | No | No | Not documented |
| Before/after view | Yes | Preview | Yes | Yes | Yes, images | Yes, images |
| Presets | Zones, pipelines, batch presets | Yes | Yes | Profiles | Yes | Not documented |
| Command line | Full | Not documented | No | No | Yes, you build it | Not documented |
| Local HTTP API | No | Yes | No | No | Yes | Not documented |
| MCP server for AI agents | Yes, Pro | Yes | Yes | No | No | Not documented |
| Apple Shortcuts | 10 actions | One ready shortcut | No | No | 3 actions | Not documented |

---

## 2. Clop (3.8.11)

**Concept:** Clop watches the places where files appear. It compresses each file at that moment.

### How it works
1. A watcher reads the clipboard, the watched folders and the drop zone.
2. Clop finds the file type and applies the skip rules.
3. Clop saves the original in a backup folder.
4. Clop runs a tool for that type, always from the original file.
5. Clop puts the result in place and shows a floating card.

### Clipboard
- Clop compresses a copied image automatically and puts it back.
- Separate switches exist for TIFF, HEIC/AVIF, image files, video files, audio files and PDF files.
- Clop can collect many results, so you paste them all in one action.
- Clop can also copy the file path with the image.
- Clop ignores apps that you select. It also ignores private and temporary clipboard data.
- A custom name template applies to clipboard images.
- Photos app: Clop compresses and resizes copied photos.
- `Ctrl-Shift-P` changes between Running, Paused (skip the next copy) and Stopped.
- The manual command also accepts paths, URLs and base64 images.

### The video clipboard question
Your notes say that this workflow was not verified. The 3.5.0 source gives this answer:
- The setting **Settings > Clipboard > Video files** exists. It is **off by default**.
- When it is on, Clop compresses a copied video file automatically.
- By default the result replaces the original file. The automatic path does not request a clipboard write.
- If the file name and extension stay the same, a paste gives the compressed file after the work ends.
- `.mov` converts to `.mp4` by default. The copied path can then be old.
- `Ctrl-Shift-C` does request a clipboard write, for video also.
- A clipboard pipeline with the step `copyToClipboard` can also do this.

### Drop zone
- The zone appears during a drag. Tap `Option` to show it at the cursor.
- Hold `Command` during the drop for stronger compression.
- Hold `Option` during the drop to keep the original.
- The zone accepts files, folders, URLs, browser images, and Photos items.
- Results can copy to the clipboard automatically.
- Preset zones run a saved pipeline on the dropped file. Tap `Control` to show them.
- App exceptions hide the zone for selected apps.

### Floating results
- Each result is a card with a thumbnail, old size, new size and action buttons.
- You can drag it out, drag all results out, or swipe to dismiss it.
- You can rename the file or change its format on the card.
- A format bar converts with one click.
- You can configure the buttons, the screen corner and the hide delay.
- Compact mode shows a list with multi-select and group actions.
- You can compare the original and the result. Audio has an A/B player.
- You can restore the original.

### Keys
Global keys use `Ctrl-Shift` by default. Hover keys use `Command` on a card.

| Global key | Action | Hover key | Action |
|---|---|---|---|
| `C` | Compress clipboard | `⌘C` | Copy |
| `A` | Stronger compression | `⌘S` | Save as |
| `-` | Reduce resolution | `⌘D` | Compare |
| `1`–`9` | Resize to 10–90% (not in the default key list) | `⌘K` | Crop |
| `X` | Increase speed | `⌘R` | Rename |
| `K` | Crop | `⌘U` | Upload with Dropshare |
| `R` | Rename | `⌘W` | Send securely |
| `Z` | Restore original | `⌘E` | Open in editor |
| `Space` | Quick Look | `⌘F` | Show in Finder |
| `Delete` / `=` | Remove / bring back | `⌘O` | Open |
| `Esc` | Clear all | `Space` | Quick Look |

In Finder, `Ctrl-O` compresses the selected files.

### Images
- Output formats include JPEG, PNG, GIF, WebP, AVIF, HEIC and JPEG XL.
- JPEG XL and WebP can be lossless. A JPEG can go to JPEG XL and back exactly.
- HDR photos stay HDR, or convert to SDR.
- Adaptive mode selects PNG or JPEG for each image. It is off by default.
- Crop by size, aspect ratio, long edge or smart crop.
- Clop can remove EXIF data and keep colour profile, dates and Finder tags.
- Animated GIF, WebP and PNG keep their animation.
- Window captures can keep their shadow.

### Video
- Encoder choices: fast (hardware), slow (software, smaller) and visually lossless.
- Output formats include MP4, HEVC, AV1, WebM, MOV and GIF.
- You can limit the frame rate, crop, resize, change the speed and remove the audio.
- Screen recordings compress when the recording stops.
- Clop keeps all audio tracks and subtitles.

### PDF
- Clop resamples images from 300 to 48 DPI, or selects the DPI automatically.
- MRC compression separates text and background in scans. It is off by default because it can damage faint text.
- Clop crops a PDF to a device screen. You can reverse this crop.
- Clop extracts pages as images.
- Signed PDFs stay unchanged unless you force the action.

### Audio
- By default WAV becomes MP3. AIFF and FLAC become AAC.
- Opus output, bitrate control and speed change are available.
- Loudness targets include −14 LUFS and −16 LUFS.
- Cover art can be compressed, removed, kept or extracted.

### Fit under size
Clop starts from the original and compresses harder until the file fits. It reduces resolution only when compression is not enough.

### Batch mode (Pro)
- More than 30 files open one window instead of many cards. You can change this number.
- Each file type has its own settings.
- Backups let you run the batch again or restore all files.
- Batch presets and recent batches are available.

### Pipelines
A pipeline is a list of steps. Example: `crop(width: 1920) -> convert(to: webp)`.
You can attach it to the clipboard, the drop zone, a folder, a preset zone or a button.

| Group | Steps |
|---|---|
| Media | `optimise`, `downscale`, `lowerBitrate`, `convert`, `crop`, `targetSize`, `extractPagesAsImages`, `stripExif`, `watermark`, `mrc` |
| Video and audio | `removeAudio`, `changeSpeed`, `capFps`, `normalize` |
| Files | `copy`, `move`, `rename`, `delete`, `fork` |
| Conditions | `if`, `ifNot` (name, type, source app and more) |
| Actions | `runScript`, `runShortcut`, `copyToClipboard`, `copyLinkForSending`, `shelveWith`, `uploadWith`, `openWith` |

### Watched folders and files
- Each type has its own folders and ignore rules (`.clopignore`).
- Limits exist for file size, resolution and number of files.
- Results go in place, to the same folder, to a selected folder or to a temporary folder.
- Name templates use codes such as `%f` (name) and `%z` (size).
- Backups are deleted on a schedule. The default is 3 days.

### Sharing and integrations
- "Send securely" makes a direct peer-to-peer link. The link can expire after 1 minute to 3 days, or never.
- Integrations: AirDrop, Dropshare, Yoink, Dockside, Dropover, Atoll.
- Shortcuts, a command line tool, a Swift SDK and an MCP server are available.
- CLI commands include `optimise`, `convert`, `crop`, `downscale`, `crop-pdf`, `uncrop-pdf`, `strip-exif`, `pipeline`, `settings`, `mcp`, `logs` and `clear`.
- MCP setup exists for Claude, Codex, Copilot CLI, Gemini CLI, OpenCode and pi.

### Other
iCloud settings sync, settings export and import, settings search, three menu bar icons, translation with the Limba app, custom encoder paths.

---

## 3. GetCompress (1.0.7)

**Concept:** One window with a queue, plus automation around it. It is the only app here with trim.

### How it works
1. You add files by drop, clipboard, folder, Raycast, link, Shortcut, MCP or HTTP.
2. A preset sets all options. You can change the options for one file.
3. JavaScript extensions build the commands for FFmpeg, gifsicle, qpdf, oxipng and other tools.
4. Jobs run in parallel, with a limit for each media type.
5. If the output is larger, the app decreases the quality and tries again.

### Input
- The mini drop zone appears when you start a drag. You drag the result out of the same zone.
- The mini drop zone has auto-show, auto-hide, a shortcut and its own preset.
- Clipboard monitoring compresses copied media and replaces it. You select the media types.
- Folder monitoring has a preset for each folder.
- Folder drops include subfolders. You can set the depth and the media types.
- Dropped files wait in the list or start immediately. `Option` reverses this for one drop.
- Output files can copy to the clipboard automatically.

### Video
- Quality levels or an exact target size.
- Original resolution, a common maximum such as 720p or 1080p, or exact dimensions.
- Output: MP4, MOV, WebM, GIF, or audio only (MP3, M4A, WAV).
- Frame rate: original, 60, 30, 24, 10 or custom.
- Codec: H.264, H.265, AV1, VP9, VP8 or a custom encoder.
- Audio: automatic, AAC, Opus, original or removed.
- Trim with exact timestamps. Transparency can be kept.

### Images
- Lossless or lossy quality. Resize by percentage or exact dimensions.
- Output includes JPG, PNG, WebP and AVIF. The vendor claims more than 107 formats in total.
- Keep the ICC colour profile. Metadata is removed by default.

### GIF
- Quality, resolution, frame rate and palette.
- Convert to MP4, WebP or WebM.
- Trim by frame or time. A player shows single frames.

### PDF
- Quality for embedded images, plus structure cleanup.
- Image format: automatic, compatible, unchanged, JPEG or JPEG 2000.
- PDF version: automatic, 1.4, 1.5 or 2.0.
- Resize images. Use grayscale or black and white. Remove metadata.

### Automation
- MCP server, local HTTP server, `getcompress://` links, Raycast extension and one Apple Shortcut.
- You can write your own extension or replace the tools.

### Other
29 languages, launch at login, hidden Dock icon, always-on-top window, notifications, sleep prevention, hardware acceleration, custom shortcuts, Finder service. The licence permits one active device.

---

## 4. Smol (1.0.55 or later)

**Concept:** A large converter for existing folders of files. It has two AI features.

### How it works
- **Classic mode** uses standard encoders. The default image quality is 75.
- **Neural mode** finds faces, text and edges. It protects those areas and compresses the background harder. The output is AVIF.
- **Convert mode** changes the format and keeps the quality high.
- **Enhance mode** upscales images and removes metadata.

By default, images resize to fit 2000 × 2000 pixels. Change this setting if you need full size.

### Input
- App window, menu bar tray, Finder Quick Action, watched folders, clipboard, MCP.
- No floating drop zone.
- The vendor states no limit on the number or size of files.

### Images
- Compress to JPEG, PNG, WebP, AVIF, HEIC or GIF. Convert also to TIFF, BMP and PDF.
- Reads RAW files: CR2, NEF, ARW, DNG.
- Neural target size: 4 to 4096 KB. The size is approximate.
- No lossless mode.

### Video
- H.265 (default) or H.264. Output: MP4, MOV, WebM, MKV.
- Quality is "High", "Web" or a CRF number from 0 to 63. Nine speed levels.
- You can reduce the resolution or remove the audio. The vendor's Clop page says that Smol cannot mute a video, but its video page says that it can.
- No crop and no GIF output.

### PDF
- Five levels: Tiny, Small, Medium, Large, Original.
- All levels encode the images again. Text stays text.
- PDF to image converts the first page only.

### Audio
- Compress to AAC, M4A, MP3, WAV, FLAC, OGG or Opus.
- 16 to 512 kbps and 8 to 192 kHz.
- Album art is lost in conversion. AIFF input failed in the vendor's own test.

### Documents
- Word, spreadsheet, presentation, table and font conversion.
- Font formats: TTF, OTF, WOFF, WOFF2.

### Metadata and upscale
- Removes EXIF, GPS, IPTC and XMP without new compression.
- Upscales 2×, 3× or 4× on the Mac.

### Automation
- One-click MCP setup for Claude Code, Codex and Google Antigravity.
- Agents can compress, convert, upscale, remove metadata, and manage presets, folders and jobs.
- Agents cannot change the licence. Overwrite is off by default.
- A separate paid web API exists. That API is a cloud service.

### Other
50 languages, before/after view, hidden Dock icon. The vendor measured 403 MB on disk for version 1.0.34.

---

## 5. SqueezeBar (2.0.0)

**Concept:** A menu bar panel with a playful floating ball. It uses Apple frameworks on the Mac.

### How it works
1. The app expands folders and finds the media type.
2. It writes to a hidden partial file. It uses the final name only after success.
3. If the copy is not smaller, it keeps the original and saves nothing. A requested format change is the exception.
4. It runs 2 jobs at once on 8 cores or fewer, and 4 jobs on larger Macs.

### Input
- Drop files on the menu bar icon, the panel or the DropBall.
- **Shake to summon:** shake the pointer during a file drag, and the DropBall appears. It is on by default.
- "Squeeze from Clipboard" accepts files or a screenshot.
- For a screenshot, the smaller image goes back to the clipboard. For files, the app saves a copy.
- One watched folder. The app processes new files only and waits until each copy is complete.
- Finder service.
- **Staged queue:** set options for each file before you start.

### Images
- Quality slider and three levels: Max Compression, Balanced, Visually Lossless.
- Resolution scale. Output: original, HEIC, AVIF, PNG, JPEG.
- WebP output is hidden if macOS cannot write WebP.
- Caution: at low quality, an opaque PNG becomes a JPEG.
- Caution: at medium quality, very large PNG files become smaller in pixels.

### Video
- HEVC, H.264 or animated GIF, with hardware encoding.
- Frame rate from 12 to 60. Resolution scale. Remove audio.
- The target bitrate is a fraction of the source bitrate, from 10% to 90%.

### Audio
- AAC (`.m4a`) output from 8 to 320 kbps.

### PDF
- 72, 150, 200 or 300 DPI, image quality, grayscale, metadata removal.
- Pages with images are rendered as pictures. Their text is no longer selectable.
- Text-only pages are copied unchanged. Locked PDFs are refused.

### Target size
- 50, 25, 10 or 2 MB, or a custom value.
- The app keeps an 8% margin for video. It reduces resolution and audio quality when necessary.
- You can lock the resolution or the audio quality.

### Results
- Side-by-side view or split slider. Video playback with mute and loop.
- History with folders, colours, batch rename and total savings.
- Pause and cancel for video and audio jobs.
- Copy the file or show it in Finder.

### Files and appearance
- Suffix (default `_min`), selected folder or subfolder. Downloads is the fallback for read-only folders.
- Three default profiles: Balanced, Compact, High Quality. You can save more.
- Accent colours, six sounds, three interface sizes, transparency and blur.
- Update checks are off by default.

---

## 6. Dinky (2.18.0)

**Concept:** A free, small app with smart defaults and strong presets. The installed size is about 15 MB.

### How it works
- Smart quality finds "photo" or "graphic" and sets the strength for each file.
- Images use `cwebp`, `avifenc`, `oxipng` and ImageIO. Video uses AVFoundation. PDF uses `qpdf` and PDFKit.
- The app skips results below a minimum saving. The default is 2%.

### Input
- Window, Dock icon, file picker and folders.
- Floating dropzone in a screen corner. It shows preset tiles, and you drag the results out. It is off by default.
- `⌘⇧V` compresses the clipboard: files, images or a link. System-wide use is a setting that is off by default.
- A web page address gives a list of its images, heaviest first.
- One global watched folder, and one folder for each preset.
- "Wait for Compress Now" holds files in a queue.

### Images
- Output: automatic, WebP, AVIF, PNG, HEIC or JPEG.
- Maximum width, percentage scale and maximum file size.
- Lossless WebP, PNG palette mode and AVIF chroma control.

### Video
- MP4 with H.264 or HEVC.
- Limits for height, frame rate and file size. Remove audio.

### Audio
- AAC, ALAC, WAV, AIFF, FLAC, MP3, with quality levels.

### PDF
- **Flatten (default):** pages become pictures. The file is smaller, but text and links are lost.
- **Preserve:** text and links stay. The saving can be zero.
- OCR adds searchable text to scans, on the Mac.
- Automatic grayscale for black-and-white scans. Maximum file size.

### Files and results
- Save next to the original, in Downloads or in a selected folder.
- Keep the original, move it to Trash or move it to a backup folder.
- Suffix, name collision rules and web-safe names.
- Keep dates and Finder comments. Metadata removal is **off by default**.
- Before/after view, Quick Look, undo for a batch, session history.
- Batch speed: 1, 3 or 8 jobs.

### Automation
- Shortcuts actions for images, video and PDF. Finder Quick Action.
- CLI: `compress-image`, `compress-video`, `compress-pdf`, `ocr`, `serve`. You build it from the source.
- `dinky serve` is a local HTTP API with a token.

### Other
13 languages including English, custom shortcuts, launch at login, sounds that change with the saving, one-click updates.

---

## 7. Froshiki (1.8.1)

**Concept:** One slider for all types. It protects quality and opens old formats.

### How it works
1. You drop files or folders.
2. One slider sets the correct value for each format.
3. If you change a setting, the app processes the files again automatically.
4. You export the results or drag them out.

If the result is larger, the app returns the original. A setting can force the conversion.

### Input
- Window, `⌘O` and menu bar icon.
- The menu bar panel stays open until you close it. You can set a global shortcut for it.
- No documented clipboard input, floating drop zone, watched folder or automation.

### Images
- Reads JPEG, PNG, HEIC, HIF, WebP, AVIF, TIFF, BMP, still GIF, TGA, JPEG 2000, PNM, PICT.
- Output: original, JPEG, WebP, HEIC, AVIF. Old formats become PNG or JPEG.
- Limit the long edge. Images are never enlarged.
- PNG colours are not reduced. EXIF and GPS data are removed.

### Video
- Reads MP4, MOV, AVI, MKV, WMV, FLV, WebM, VOB, RM and more.
- Output: MP4 with H.264 or HEVC. You can set the resolution.
- A notice appears when subtitles or extra audio tracks are lost, or when a damaged file converts only partly.

### Audio and PDF
- Audio output: M4A or MP3. Tags and artwork stay.
- PDF: only the images change. Text, signatures, highlights and forms stay.

### Results
- Card view and list view. Sort by size, resolution, bitrate and duration.
- Image comparison with zoom, and per-file adjustment.
- Sequential names such as `ipad-mini-1`.
- `⌘C` copies results. `⇧⌘E` exports all.

### Other
English and Japanese. The app size is 8.9 MB.

---

## 8. Corrections to the first comparison

| First claim | Finding |
|---|---|
| Clop: video clipboard is not verified | The setting exists, but it is off by default. See section 2. |
| Smol: automatic clipboard images | The vendor's pages disagree. |
| GetCompress is closest to the requirement | Its website supports this. It is not tested, and no trial is documented. |
| SqueezeBar: paste input only | A pasted screenshot also returns to the clipboard. |
| Froshiki: clipboard not verified | No source documents clipboard input. `⌘C` output exists. |

## 9. Unique features

- **Clop:** pipelines, secure direct links, speed change, watermark, copied photos, preset zones.
- **GetCompress:** trim, frame player, own extensions, PDF version control, Linux.
- **Smol:** neural compression, upscale, Office files, fonts, RAW input.
- **SqueezeBar:** shake to summon, options per queued file, history folders.
- **Dinky:** OCR, web page image list, content detection, batch undo.
- **Froshiki:** old formats, damage notices, one slider for all types.

## Sources

- Clop: <https://lowtechguys.com/clop/>, <https://files.lowtechguys.com/clop/changelog.html>, <https://github.com/FuzzyIdeas/Clop>
- GetCompress: <https://getcompress.com/features/>, <https://getcompress.com/docs/>, <https://github.com/getcompress/extensions>
- Smol: <https://smolmac.com/>, <https://smolmac.com/mcp>, <https://smolmac.com/compare/clop-alternative>, <https://smolmac.com/compare/smol-vs-dinky>
- SqueezeBar: <https://github.com/MrBunUniverse/SqueezeBar>
- Dinky: <https://dinkyfiles.com/>, <https://github.com/heyderekj/dinky>
- Froshiki: <https://apps.apple.com/us/app/froshiki-compress-any-file/id6761486930>, <https://yuiami.jp/froshiki/>
