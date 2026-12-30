# RustyClipper competitive review, build 3

Historical notes. See the [build 12 comparison](comparison.md) for current behavior.

**29 December 2026 · macOS build 3 · Product and engineering priorities**

This review describes build 3. [Build 4](../README.md) adds selection, handoff copies, per-file and combined limits, comparison and automation. The [mixed-batch regression](../tests/check-batch.sh) uses the same 2 MB example below. The new implementation still needs comparative field testing with real destinations.

**Build the fastest reliable way to put exactly the intended files into a draft, within the recipient’s limits.** Keep the drop as the one-gesture shortcut. Let people review the set, the total size and the tradeoffs before they use it.

RustyClipper already combines collection, compression and file delivery in a small Mac app. [Pouch](https://apps.apple.com/us/app/pouch-drag-drop-shelf/id6818646514?mt=12) offers a playful shelf and mixed-media reduction for free. [Clop](https://lowtechguys.com/clop/) can send optimized files straight to [Dropover](https://dropoverapp.com/tips). [GetCompress](https://getcompress.com/features/) already documents drag in, compress and drag out. A distinctive drop can help people remember us. Reliable attachment preparation would give them a reason to switch.

## What the evidence supports

I reviewed [the running product’s source](../src/main.rs), the local signed bundle, existing test artifacts and public product documentation. The [original six-app research](competitor-features.md) covers more individual settings. Competitor features below are documented claims, sometimes paid or platform-specific. I did not install or run competitors, send files to chats, or benchmark competitors against RustyClipper. Missing documentation is inconclusive.

| Question | Current evidence | Judgment |
|---|---|---|
| Is the app small? | The current bundle totals 11,886,794 bytes, including the helper and icon. [Earlier bundle measurements](design.md#4-targets) recorded approximately 11 MB for SqueezeBar, 16 MB for Dinky and 159 MB for Clop. Versions and packaging differ. | Meets our 15 MB Mac goal. No smallest-app claim. |
| Is the drop responsive? | The existing Metal trace recorded 247 presented frames over about 4.09 seconds, averaging 60.1 fps. That exercise animated the drop. | Good evidence for motion on one Mac. Idle power, memory and paste-to-ready latency under load remain open. |
| Is compression competitive? | The [PNG engine](../src/engine.rs#L105) checks decoded samples and colour metadata. The [media worker](../macos/MediaWorker.swift#L65) checks image dimensions and alpha presence, PDF structure and extracted text, and video duration and track counts. | Useful safeguards. None establishes superior lossy quality, readable fine print, colour fidelity across conversions or audio sync. |
| Is sharing reliable? | The [drag test](../src/job.rs#L429) verifies copy-only file paths, without a plain-text path, frozen at mouse-down. The [manual queue](../src/queue.rs#L54) holds later arrivals for a new batch. | Strong behavior worth keeping. Actual receiver acceptance, multi-file paste and upload completion remain unverified. |
| Is it ready to distribute? | [Packaging](../macos/package.sh) uses ad hoc signing. The app calls macOS clipboard and media frameworks, and [the build](../build.rs) compiles Swift. | A local Mac build. Budget for [Developer ID and notarization](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution) before external Mac distribution. Windows, Linux and browser delivery are still proposals. |

## Who sets the bar

| Product | What a user gets | What RustyClipper should learn |
|---|---|---|
| [Pouch](https://apps.apple.com/us/app/pouch-drag-drop-shelf/id6818646514?mt=12) | Free Mac shelf with clipboard history, multi-select, Quick Look, locks, stacks, and reduction for pictures, video, sound and PDFs. It can remove unlocked items after drag-out. | Closest shelf competitor. Let users finish a batch and prevent accidental reuse in another conversation. Its playful visual identity also competes with ours. |
| [Clop](https://lowtechguys.com/clop/) · [changelog](https://files.lowtechguys.com/clop/changelog.html) | Clipboard automation, pipelines and original-based retries for image, video, PDF and audio size caps. The compact list supports dragging a selection. The changelog documents a fix for only the first file arriving. | Closest automation rival. Test how many files the receiver actually gets. Beat Clop alone and paired with Dropover on time to a correct draft. |
| [GetCompress](https://getcompress.com/features/) | Drop zone with direct drag-out, clipboard replacement by media type, per-file presets, watched folders, video and GIF trim, video byte targets. [Offers Mac, Windows and Linux](https://getcompress.com/). | Closest end-to-end compression competitor. Give collection and automatic clipboard replacement independent controls. |
| [Dinky](https://dinkyfiles.com/) · [README](https://github.com/heyderekj/dinky/blob/main/README.md) | Free and open source. Auto-detects graphics versus photos, supports manual per-file formats, image comparison, output folders, presets, size targets and OCR for scans. | Sets a strong free baseline. Add per-item choices, particularly for screenshots and scans. |
| [SqueezeBar](https://github.com/MrBunUniverse/SqueezeBar) | Mac and Windows. On Mac, shake to summon a floating target. Profiles, per-file controls, folder watching and split comparison. | Make the drop easy to summon and easy to get out of the way. |
| [Compresto](https://compresto.app/) · [queue recovery](https://compresto.app/blog/compresto-1-33) | Folder batches, trim, file-specific settings, upload size targets and recovery of queued work. | Resume interrupted jobs and let one long recording use different limits from a screenshot. |
| [BatchOptimize](https://apps.apple.com/us/app/batchoptimize-compress-media/id6802534677) | Direct drag-out, image and PDF inspection, explicit reasons for skipped files, format-specific size controls, animated media and queue recovery. | Direct file dragging alone is easy to match. Show what changed, what was skipped and why. |
| [Smol](https://smolmac.com/) · [feature detail](https://smolmac.com/compare/smolr-vs-smol) | Image size targets, broad conversion, metadata removal, and a vendor-published equal-quality image test. | Publish comparable results and originals. The vendor’s photographic corpus does not establish screenshot or video quality. |
| [Froshiki](https://apps.apple.com/us/app/froshiki-compress-any-file/id6761486930?mt=12) | Global popover shortcut, older file formats and explicit warnings for partial or missing media. | Tell people when a conversion would discard information. Keep the ordinary flow short. |
| [Dropover](https://dropoverapp.com/tips) · [product overview](https://dropoverapp.com/) | Select subsets, preview, sort, rename, pin and dock shelves, and separate projects. | Benchmark shelf usability independently of compression. A user often wants two of four files. |
| [ByteTrim](https://github.com/Enderman9990/bytetrim) · [Squishr](https://twoplus11.com/squishr/) | Video target-size workflows with measured output and retries. ByteTrim documents a short preview and explicit failure when the limit cannot be reached. | Show the likely quality cost before a long export. Never label an oversize output as fitting. |
| [Msty Handy](https://docs.msty.ai/handy/how-to/photo-batch-under-email-limit) · [SizeCap](https://sizecap.com/) | A single total budget for a set of photos. Handy describes allocating more bytes to faces or text and checking small print. SizeCap works locally in the browser. | Combined limits already exist for photos. The opportunity to validate is a mixed set, in a floating tray, with per-file constraints and direct delivery. |

Free products cover much of the basic workflow. [Clop](https://lowtechguys.com/clop/) lists €15 lifetime and [Dropover](https://dropoverapp.com/) lists US$7.99 for Pro. A paid RustyClipper needs to save a repeated round of failed uploads, manual conversions or attachment checking. Validate willingness to pay after users have experienced that benefit. Prices are snapshots.

## An upload that looks successful but still fails

The following are actual byte counts from the prior local [synthetic fixtures](../tests/MediaFixtures.swift). The 2 MB cap is an illustrative product test. MB below means 1,000,000 bytes.

| File | Original bytes | Balanced output bytes | Output |
|---|---:|---:|---|
| Two-page PDF | 2,352,179 | 593,964 | PDF |
| One-second recording | 9,118,489 | 1,099,182 | MP4 |
| Photo | 1,038,753 | 495,767 | JPEG |
| **Total** | **12,509,421** | **2,188,913** | **82.5% reduction** |

Every file passes a **2 MB per-file** test. The same set exceeds a **2 MB total** limit by **188,913 bytes**. If the user locks the PDF and image, the video has at most **910,269 bytes**. That is a budget, not evidence that this video can meet it at acceptable quality. The current summary emphasizes 10.32 MB saved. The more useful line is **“3 selected · 2.19 MB total · 189 KB over.”**

Real requirements vary. [Gmail](https://support.google.com/mail/answer/6584?hl=en) distinguishes total attachment limits and administrator-controlled accounts. [Discord](https://support.discord.com/hc/en-us/articles/25444343291031-File-Attachments-FAQ) describes per-file limits that can vary by account and experiment. Make caps editable, distinguish MB and MiB, and include optional headroom. Never infer a destination’s current policy just because the pointer entered a window.

## What we overlooked in our own workflow

These are source-level findings and reproducible scenarios to verify. They are not reports of user data loss.

| Priority | What can go wrong today | Change and acceptance test |
|---|---|---|
| P0 | **Wrong conversation.** [The floating drop](../src/panel.rs#L51) takes every ready row at press time. A new batch does not retire earlier results. A clipboard capture arriving *before* the press also qualifies. | Separate collected items from the outgoing selection. Start with the latest explicit batch selected. New background captures stay unselected. Support select, exclude, reorder, pin, clear and undo. Drag A, then add B for another chat. The next drag must contain only B unless A was explicitly included. |
| P0 | **Incomplete handoff.** With four intended attachments and one still running, [the badge](../src/panel.rs#L104) can show three with a check. “Ready” also includes unchanged originals. | Show **3 of 4**, with separate states for compressed, original, failed and waiting. Keep the selected set together. Offer an explicit **Drag 3 now** escape hatch. A canceled or rejected drag retains the set. An accepted drag can mark items used without deleting the files or claiming the message was sent. |
| P0 | **The right name can point to the wrong bytes.** [Drag validation](../src/panel.rs#L39) checks that a path exists. [Copy validation](../src/job.rs#L67) compares length. A replaced file of equal length can pass. A temporary movie copied as a [file URL](../src/clipboard.rs#L109) can disappear when its row is removed or the app quits. | Revalidate source identity and revision before processing and export. Stage immutable, uniquely named copies for the handoff. Retain temporary files during import, provide **Save As**, **Copy as file** and a bounded cleanup policy. Replace a file in place, delete it, clear immediately after copying, then paste. No wrong file or silent partial export. |
| P0 | **The original clipboard promise is incomplete.** [Collection](../src/main.rs#L147) gathers in the background. Only one directly pasted eligible item can auto-return. Finder copies, batches and TIFF clipboard captures follow different paths. | Keep safe collection as the default when enabled. Offer separate **Collect only** and opt-in **Replace if unchanged** rules by type. Preserve item order and representations. Skip private sources, add excluded apps and a timed pause. If the user copies text during a job, keep the text. |
| P0 | **Smaller can still be unusable.** There is no destination rule. Both [PNG](../src/engine.rs#L124) and [native output](../src/job.rs#L402) require 3% savings. A 2.01 MB input reduced to 1.99 MB would be discarded despite crossing a 2 MB cap. | Give explicit size, format and metadata requirements priority over the savings threshold. If a conversion is required, never silently send an incompatible original. Show the reason and a safe next action. |
| P1 | **The batch can change under the user.** [Manual release](../src/queue.rs#L54) freezes membership, but [quality is read when each job starts](../src/main.rs#L66). A settings change halfway through can silently change pending outputs. | Snapshot settings per job. Show format, dimensions, duration, target and quality. Offer **Apply to waiting** explicitly. Retain the source for per-item retry, compare and undo without recompressing a previous result. |
| P1 | **A long video blocks the next screenshot.** The [queue](../src/queue.rs#L110) runs one worker. Rows show activity without percent, estimated time or recovery. | Add progress and priority. Allow a bounded quick-image lane when memory permits. Resume pending file references after interruption with consent. Test a screenshot behind a large movie and cancellation with little free disk space. |
| P1 | **Local processing does not establish what leaves the device.** There is no inspectable metadata policy. The [PNG checks](../src/engine.rs#L84) preserve EXIF. A fallback to the original can restore private tags or unsupported formats. | Separate **Keep metadata** from **Remove location and author data**. Report exactly what was removed or retained. Verify GPS, orientation, ICC, PDF author and video location fixtures. If removal was requested but cannot be verified, do not silently share the original. See [ImageOptim’s controls](https://imageoptim.com/help/prefs.html). |

## What to build, in order

1. **Make a drag predictable.** One selected batch, item checkboxes, a stable ready/total count, combined bytes, previews, a clear post-drop state and safe file lifetime. Keep the one-step drag when all intended items are ready. Test the actual receiving apps first.
2. **Fit the destination.** Let the user specify a per-file cap, a total cap, both, permitted types, maximum count and optional headroom. Start with a size check that explains the shortfall. Add bounded retries from the originals. Lock acceptable files, protect small text and transparency, and offer to trim or resize the most expensive item. Inspect the actual exported bytes and formats again. If no acceptable result exists, show what to change.
3. **Make quality reversible.** Quick Look on Space, a zoomed image comparison, PDF page checks and a short video preview. Add compatible JPEG/PNG and H.264/AAC exports where available, explicit HEIC/WebP/AVIF choices, mute, trim, resize, metadata controls, destination folders and re-run from original. Give dropped files a temporary-only option to avoid Finder clutter.
4. **Make it easy to keep using.** Add a global summon shortcut, edge docking or show-on-drag, Finder Quick Action, launch at login, exclusions, notifications, reusable destinations and folder rules. Prepare a signed, notarized distribution and a reliable update path. Validate Windows and Linux clipboard and drag behavior early, keeping the media interfaces replaceable.
5. **Expand where usage warrants it.** Standalone audio, animated GIF/WebP, WebM/MKV, SVG and scan OCR are credible gaps. Track requested formats in opt-in feedback. Defer accounts, hosted links, full screen recording, Office conversion, AI upscaling and an automation server until the core workflow earns repeat use.

Treat competing code as reference material. Keep the existing permissive, unpaid dependency policy and local processing. Do not promise that every input can be made small enough.

## How to prove a lead

Measure the **percentage of tasks that put exactly the intended, readable attachments into a compatible draft on the first try**. Record omissions, extras, wrong format, oversize results and quality failures separately. Never press Send. Use synthetic, non-sensitive material and local test receivers first. Obtain consent before using third-party drafts that may upload on attachment.

| Comparison | Protocol | Proposed release criterion |
|---|---|---|
| Real handoff | Compare RustyClipper, Pouch, GetCompress, Dinky and Clop with Dropover. Rotate order across users. Stage four items, select two, add another copy mid-drag, cancel, retry, switch chats. Cover Finder, a local browser drop target, native Mail and authorized chat drafts. | Zero unintended attachments, missing intended files, paths pasted as text or overwritten newer clipboard items in the regression suite. Show unsupported targets plainly. |
| Limit compliance | Test per-file and total limits, mixed formats, already-small inputs, impossible limits, duplicate names and outputs within 3% of the cap. Compare per-file behavior with Clop, Compresto and BatchOptimize, and total photo limits with Handy or SizeCap. | Zero false “fits” reports. Publish the share of feasible batches completed, including refusals, and the number of retries. |
| Size and fidelity | Use at least 100 varied assets, including fine UI text, photographs, scans, transparent images, phone clips, screen recordings and PDFs with links. Compare at matched visual quality and again at matched bytes. Verify PNG samples, legibility, PDF text and links, video sync and track preservation. Include blinded human checks. | Show median and worst cases by input class. No superiority claim from preset names or synthetic examples. Count unchanged, failed and unsupported files. |
| Speed and cost | Same Mac and power state, pinned builds, cold and warm runs. Measure elapsed time to a correct draft, user actions, p50/p95 time to ready, peak memory, closed-panel memory, energy, installed footprint and animation under load. | Meet the existing 15 MB, 30 MB idle and 500 ms screenshot goals or document misses. Claim a workflow win only after beating the best tested rival on median time without lowering success or quality. |

If users can already complete the mixed-file task as quickly and reliably in Pouch or Clop plus Dropover, revisit the workflow before adding more formats. The advantage to prove is one correct drag with fewer decisions and retries.
