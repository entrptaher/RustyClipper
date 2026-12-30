# Platform plan

The common task is to select attachments, set one total and optional per-file limits, see what fits and share the intended files. The same acceptance tests apply to every implementation.

| Target | Available now | Next proof before claiming support |
|---|---|---|
| macOS | Native tray, CLI, MCP and Finder workflow | Verify signed distribution, live external drops, login, multiple displays and older supported macOS versions. |
| Web | Local HTML and installable app files for HTTPS. Images, compatible video, individual downloads and ZIP. | Repeat the media suite in Firefox and Safari. Check cancellation, audio and memory under load. |
| Windows | Earlier Edge run completed five browser inputs. | Implement file-list clipboard and drag, tray and system codec adapters. Test Explorer and draft drops on a clean VM. |
| Linux | Earlier Chromium run completed five browser inputs. | Verify file URI handling, portals, tray fallback and codec availability under Wayland and X11. |
| iPhone and iPad | Responsive web layout, web manifest and conditional file sharing. Touch sizes tested in Chromium emulation. | Check Safari and Home Screen launch on hardware. Test Photos, Files, memory pressure and receiving drafts. Evaluate a native share extension. |
| Android | Same mobile web route and download fallback. | Verify installed launch, file picker and multi-file sharing on hardware. Test activity changes and large camera files. |

There are no native Windows, Linux, Android or iOS packages in this build. The hosted edition requires a static host. No public deployment or account is required for the local HTML file.

## Engineering sequence

1. Run the [browser smoke test](../tests/browser.mjs) and the same mixed corpus on each browser. Record actual supported input and output types, device, memory failures and elapsed time. Confirm an unavailable share sheet always leaves a downloadable file.
2. Extract batch allocation, naming and verification from the AppKit binary into a portable Rust crate. Preserve tests for frozen selections, mixed limits, cancellation and refusal to publish invalid output. The current [build script](../build.rs) invokes Xcode and compiles Swift workers.
3. Give each desktop shell native file, clipboard and codec adapters. Prefer existing system APIs and permissively licensed libraries. Review transitive licenses before packaging. Keep the CLI usable without the GUI.
4. Validate real mobile sharing before adding native extensions. Only process explicitly selected files. Stage temporary results long enough for the receiving app to copy them, then expire them. Never depend on background clipboard monitoring on phones.

## Release checks

Use one mixed batch, one impossible cap, duplicate names, transparent artwork, a document with links and a clip with sound. Verify size and type at the receiver, preserve originals, cancel during encoding, cancel the share sheet and retry with the same selection. Test offline start, accessibility settings, cold start, memory and battery. Report unsupported cases alongside successful ones.
