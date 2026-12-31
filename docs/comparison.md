# Which tool gets the attachments into the draft?

30 December 2026 · RustyClipper build 12 · [Test notebook](capability-comparison.md)

A useful test starts with a recipient. The form accepts at most three files, no more than 1 MB each and 2 MB together. The PDF must stay readable, the video must play with sound and the photo must still look good. Which tools can finish that job without a second app?

## What we measured

RustyClipper processed a two-page PDF, a MOV and a JPEG with a **2,000,000-byte combined cap** and resizing allowed. The actual test set only the total. All three outputs also came in under 1 MB each.

| Attachment | Input | Output | Result |
|---|---:|---:|---|
| Book | 2,352,504 B | 594,295 B | PDF |
| Recording | 9,118,489 B | 565,006 B | MP4 |
| Photo | 1,038,753 B | 495,767 B | JPEG |
| **Total** | **12,509,746 B** | **1,655,068 B** | **344,932 B spare** |

[Watch the handoff](../assets/media/rustyclipper.mp4) · [See the current Smart tray](../assets/media/ready.png) · [Run the current batch test](../tests/check-batch.sh)

All three files reached an offline draft in a separate browser test. The cursor in the film illustrates the transition between captures. The test stops before sending anything. The figures measure file bytes. A mail service can count additional encoding overhead.

## Where the workflow differs

The links in this table lead to product documentation. A missing claim in a product description cannot establish that a feature is absent.

| If the job is… | Start with | What to compare in RustyClipper |
|---|---|---|
| Share several PDFs, photos and videos under one total | [Compress](https://apps.apple.com/us/app/compress-photos-video-pdf/id6848313324) offers a shared or individual limit and reports the smallest attempt. | Set both limits together, reserve headroom, lock one result and refit the rest. Check the final selection before dragging. |
| Merge photos and PDFs into one document | [FitsUnder](https://fitsunder.com/) offers a combined PDF, separate caps or one shared allowance. | RustyClipper keeps attachments separate. Use a merger if the recipient requires one PDF. |
| Process everything copied or captured | [Clop](https://lowtechguys.com/clop/) supports clipboard optimization and pipelines attached to drop zones and folders. | Stage several clipboard arrivals unchecked, then choose what belongs in this conversation. Collection is opt-in. |
| Compare video compression attempts | [CompressO](https://compresso.codeforreal.com/blog/compresso-4/) samples a clip, retries for size and retains attempts. | RustyClipper retries from the source and offers original/result preview. It lacks a persistent attempt gallery. |
| Move files between apps without opening a full window | [GetCompress](https://getcompress.com/features/) has a transient drop zone and per-file presets. [Dinky](https://github.com/heyderekj/dinky) supports a floating target and dragging results back out. | Drag a frozen set of file copies from the floating icon. Cancel the drag to keep the selection. |
| Repeatedly drop a folder of mixed media | [SqueezeBar](https://github.com/MrBunUniverse/SqueezeBar) offers folder watching, paste and a shake-to-summon target. | Use a watched folder or manual queue. A background arrival stays outside the active selection. |
| Use an agent to compress assets | [Smol](https://smolmac.com/) documents MCP and dedicated media tools. | Run the local CLI or stdio MCP server. Explicit output paths and a combined cap make the whole batch checkable. |

## Whole-app comparison on Linux

We ran the RustyClipper browser edition and CompressO 4.3.0 on the same Linux machine. Each pair used the same three source files, kept the original dimensions and had no file size cap. Counts below are total output bytes.

| Request | RustyClipper web | CompressO | What we verified |
|---|---:|---:|---|
| Lossless PNG, RGB input | 5,176,278 | 3,450,925 | Every decoded pixel matched the source. |
| Lossless PNG, RGBA input | 5,176,393 | 3,451,024 | The second run also preserved transparency. |
| WebP, quality 90 | 500,602 | 620,526 | Chromium added an ICC profile. The encoded VP8 image data differed too. |

CompressO wrote **33.3% fewer PNG bytes** on both sets. RustyClipper web wrote **19.3% fewer WebP bytes** and scored higher RGB PSNR on each of the three test images, but the two products applied different metadata policies. Treat the WebP row as a qualified result. These numbers do not establish a speed ranking or performance across all file types.

[Linux measurements and hashes](benchmarks/linux-results.json) · [Reproduction steps](benchmarks/README.md)

## Matched WebP conversion

Three identical, metadata-free RGB inputs went through RustyClipper, the isolated WebP function from CompressO 4.3.0 and cwebp. Each used lossy WebP quality 90, original dimensions, no metadata and no size cap. The three encoders produced **identical bytes on each image**, totaling 500,370 bytes per implementation. [Settings, hashes and reproduction steps](benchmarks/README.md)

This result covers the encoder. The browser, preprocessing, queues and whole-app speed are separate questions. The earlier tests used different formats or quality policies, so they cannot rank the products.

## RustyClipper and BloodyClipper

The first [BloodyClipper](https://github.com/entrptaher/BloodyClipper) build uses Blood UI and calls the RustyClipper engine. With the same three inputs and one 2 MB combined limit, the Rust and Blood entry points each produced 594,295, 565,006 and 495,767 bytes. This checks that both front ends deliver the same file sizes. They share a codec implementation.

## Icon research

[PDF Shrink](https://apps.apple.com/us/app/pdf-shrink-compress-your-pdfs/id1521373577?mt=12) uses a clamp. [Infyicon](https://infyicon.com/free-icon/file-compressor-squeeze_3793) shows a pinched page with side arrows. [Streamline](https://www.streamlinehq.com/icons/download/compress-pdf-fill--32912) already combines a document and inward chevrons.

The [RustyClipper drawing](../assets/icon.svg) has an offset Z-shaped paper fold, a cream corner and two dark chevrons. The crease closes as the two halves approach. That silhouette and motion are the distinguishing details. This search cannot establish worldwide uniqueness or name clearance.

## How to challenge these results

Repeat on identical sources with fixed output types, resolution, audio tracks, metadata and size rules. Record failures and oversized outputs. Inspect small text and transparent edges, compare matched video frames, listen for clipping, check PDF links and searchability, and verify the exact received files. Report median and slowest of at least five runs per setting on the same hardware. Keep local encode time separate from upload and download.
