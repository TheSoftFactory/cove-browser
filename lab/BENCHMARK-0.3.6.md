# Ten sites, streaming video and WebGPU on Apple silicon

Cove Lab 0.3.6 used less memory in all three matched ten-site runs. The average loaded footprint fell from 884.9 to 855.7 MiB, a saving of 29.1 MiB. Cove 0.4.2 used 800.2 MiB. Safari started at 340.3 MiB in its existing session and reached 1,345.8 MiB. Relative to their own baselines, the ten tabs added 657.2 MiB to Lab 0.3.6, 721.2 MiB to Cove 0.4.2 and 1,005.5 MiB to Safari.

Renderer CPU was essentially unchanged at 9.303 seconds on 0.3.5 and 9.302 on 0.3.6. Including application startup gave 9.605 and 9.586 seconds. The first 15 seconds of loading cost 0.026 seconds more on average. The following 100 seconds saved 0.027. These trials do not demonstrate a repeatable full-session renderer CPU reduction.

Whole-browser CPU fell 5.5% on average, from 16.483 to 15.577 seconds. The first pair had unusually high host activity. The other two pairs showed a smaller 1.2% reduction.

In the minute-long test with nine public sites behind it, Lab 0.3.6 ran the 1080p WebGPU scene at 60 FPS while playing all 3,600 frames of 1080p60 H.264 video. The separate 4K60 clip had one brief wait each time we ran it.

## Ten public sites

The first six rows show CPU time in seconds. One logical core at full load is 100%. Lab columns average three trials per build. The comparison uses one run each of Cove 0.4.2 and Safari. An earlier Cove 0.4.2 run appears in the discussion of variability.

| Measurement | Cove Lab 0.3.6 | Cove Lab 0.3.5 | Cove 0.4.2 | Safari 27.3 |
|---|---:|---:|---:|---:|
| Page CPU time · including short processes | 9.302 s | 9.303 s | 8.316 s | 14.514 s |
| Page load time on CPU · 0–15 s | 7.412 s | 7.386 s | 8.205 s | 13.162 s |
| Page CPU time · 15–115 s | 1.890 s | 1.917 s | 0.111 s | 1.351 s |
| Browser CPU time · including short processes | 15.577 s | 16.483 s | 14.354 s | 22.340 s |
| Browser load time on CPU · 0–15 s | 12.571 s | 12.666 s | 12.909 s | 18.649 s |
| Browser CPU time · 15–115 s | 3.006 s | 3.817 s | 1.445 s | 3.691 s |
| Full-session mean page CPU | 8.085% | 8.086% | 7.227% | 12.612% |
| Full-session mean browser CPU | 13.540% | 14.326% | 12.475% | 19.413% |
| Page CPU · 25–115 s | 1.228% | 1.143% | 0.107% | 1.132% |
| Browser CPU · 25–115 s | 2.220% | 2.605% | 1.519% | 3.491% |
| Host CPU · 25–115 s | 0.6453% | 1.1563% | 0.4990% | 0.4710% |

## Including application launch

This adds CPU from a fresh process through 11 seconds of startup to the 115-second workload. This check catches work pulled into startup. Safari was already running, so it has no equivalent cold process measurement. The first two rows cover launch alone.

| Measurement | Cove Lab 0.3.6 | Cove Lab 0.3.5 | Cove 0.4.2 |
|---|---:|---:|---:|
| Page CPU before dispatch | 0.284 s | 0.301 s | 0.132 s |
| Browser CPU before dispatch | 1.731 s | 1.743 s | 0.856 s |
| Page CPU including launch | 9.586 s | 9.605 s | 8.448 s |
| Browser CPU including launch | 17.308 s | 18.225 s | 15.210 s |

## Physical memory

The peak is the largest sample after dispatch. Loaded and late footprints are medians. Added footprint subtracts the pre-dispatch baseline.

| Measurement | Cove Lab 0.3.6 | Cove Lab 0.3.5 | Cove 0.4.2 | Safari 27.3 |
|---|---:|---:|---:|---:|
| Starting footprint | 198.5 MiB | 200.1 MiB | 79.1 MiB | 340.3 MiB |
| Peak sampled footprint | 1,002.8 MiB | 1,016.0 MiB | 804.1 MiB | 1,392.2 MiB |
| Footprint · 25 s | 863.8 MiB | 891.3 MiB | 801.0 MiB | 1,352.2 MiB |
| Footprint · 25–55 s | 855.7 MiB | 884.9 MiB | 800.2 MiB | 1,345.8 MiB |
| Added footprint · 25–55 s | 657.2 MiB | 684.8 MiB | 721.2 MiB | 1,005.5 MiB |
| Footprint · 55–115 s | 847.5 MiB | 877.0 MiB | 799.1 MiB | 1,339.3 MiB |
| Average footprint · 15–115 s | 857.8 MiB | 886.9 MiB | 799.9 MiB | 1,345.5 MiB |
| Host footprint · 25–55 s | 97.1 MiB | 105.4 MiB | 34.3 MiB | 96.4 MiB |
| Page-process footprint · 25–55 s | 671.7 MiB | 692.2 MiB | 613.0 MiB | 1,162.2 MiB |

## Where memory went

These are averages of the four samples at 25–55 seconds so that the roles add up before rounding. Lab 0.3.6 used 62.3 MiB more for the host and 60.2 MiB more for page processes than Cove 0.4.2. Other processes include graphics, networking and the workspace bridge where present.

| Role | Cove Lab 0.3.6 | Cove Lab 0.3.5 | Cove 0.4.2 | Safari 27.3 |
|---|---:|---:|---:|---:|
| Host | 96.6 MiB | 104.3 MiB | 34.3 MiB | 96.4 MiB |
| Page processes | 673.2 MiB | 693.1 MiB | 613.0 MiB | 1162.7 MiB |
| Other processes | 87.0 MiB | 86.8 MiB | 153.1 MiB | 87.3 MiB |
| Combined | 856.8 MiB | 884.2 MiB | 800.4 MiB | 1346.4 MiB |

## Streaming video

Each silent test pattern contains 720 frames at 60 fps, encoded with FFmpeg. Loopback HTTP responses including range requests are paced individually at 16 Mbit/s for the two 1080p clips and 40 Mbit/s for 4K. The 1080p streams target 8 Mbit/s and 4K targets 24 Mbit/s. A browser can open more than one response. Resolution refers to the encoded source, which the browser scales to the window.

Played frames equal the video element’s total frame count minus its reported drops. Frame accounting can vary by browser. FPS uses elapsed time from the first playing event through the end. Waiting events count pauses after playback starts. The first frame timestamp comes from a video frame callback where available. The tests with nine sites open add the first nine destinations before opening the test page. Real networks, protected content, adaptive bitrate switching, audio sync and long sessions require separate checks.

The two Lab 0.3.6 runs each had one 4K60 waiting event of about 85 ms. Both 1080p formats avoided waits. The WebKit frame totals sometimes fell far below 720 despite reaching the end of the source. Those rates and drop counts are omitted. A missing value says nothing about the quality a viewer saw.

| Browser | Clip | Played / total | Drops | Waits | Waiting ms | First frame ms | FPS |
|---|---:|---:|---:|---:|---:|---:|---:|
| Cove Lab 0.3.6 | 1080p60 H.264 | 719/720 | 1 | 0 | 0 | 114.7 | 59.91 |
| Cove Lab 0.3.6 | 1080p60 VP9 | 720/720 | 0 | 0 | 0 | 58.3 | 60 |
| Cove Lab 0.3.6 | 4K60 H.264 | 719/720 | 1 | 1 | 84.7 | 49.7 | 59.49 |
| Cove Lab 0.3.5 | 1080p60 H.264 | 720/720 | 0 | 0 | 0 | 126.3 | 59.99 |
| Cove Lab 0.3.5 | 1080p60 VP9 | 720/720 | 0 | 0 | 0 | 53.2 | 59.99 |
| Cove Lab 0.3.5 | 4K60 H.264 | 718/720 | 2 | 1 | 72.8 | 55.8 | 59.46 |
| Cove 0.4.2 | 1080p60 H.264 | Incomplete | — | 0 | 0 | 106 | — |
| Cove 0.4.2 | 1080p60 VP9 | 720/720 | 0 | 0 | 0 | 83 | 60 |
| Cove 0.4.2 | 4K60 H.264 | Incomplete | — | 0 | 0 | 86 | — |
| Safari 27.3 | 1080p60 H.264 | Incomplete | — | 0 | 0 | 128 | — |
| Safari 27.3 | 1080p60 VP9 | Incomplete | — | 0 | 0 | 96 | — |
| Safari 27.3 | 4K60 H.264 | Incomplete | — | 0 | 0 | 109 | — |
| Lab 0.3.6 + nine sites | 1080p60 H.264 | 719/720 | 1 | 0 | 0 | 56.2 | 59.91 |
| Lab 0.3.6 + nine sites | 1080p60 VP9 | 720/720 | 0 | 0 | 0 | 54.8 | 59.99 |
| Lab 0.3.6 + nine sites | 4K60 H.264 | 719/720 | 1 | 1 | 84.6 | 48 | 59.49 |
| Lab 0.3.5 + nine sites | 1080p60 H.264 | 719/720 | 1 | 0 | 0 | 54.1 | 59.91 |
| Lab 0.3.5 + nine sites | 1080p60 VP9 | 718/720 | 2 | 0 | 0 | 56.4 | 59.83 |
| Lab 0.3.5 + nine sites | 4K60 H.264 | 719/720 | 1 | 1 | 81.2 | 50.5 | 59.51 |

## Checking the WebKit counters

On the standalone runs, the H.264 counters returned only 1 or 7 total frames on WebKit. Safari reported 684 on VP9. Each source lasted 12 seconds and reached its end. These incomplete readings would produce misleading frame rates.

We ran a separate video-only check that kept requesting frame callbacks and sampled the quality counter each time. “At end” gives the final quality counter. “Max during” is the largest total read in the callbacks. “Submitted” counts frames sent for composition according to the callback metadata. “Callbacks” shows how many times the script ran. A missed callback does not establish that the display skipped a frame. This diagnostic adds per-frame work and Safari still had the benchmark tabs open. Its counts do not replace the first runs.

The follow-up quality counter reached 720 for all six clips. WebKit’s separate submission counter recorded 687–699 on H.264 and 720 on VP9. This difference rules out interpreting the first raw H.264 counts as playback speed. It still leaves uncertainty about the exact number of frames the viewer saw.

| Browser | Clip | At end | Max during | Submitted | Callbacks | Last timestamp |
|---|---:|---:|---:|---:|---:|---:|
| Cove 0.4.2 | 1080p60 H.264 | 720 | 720 | 687 | 673 | 11.97 s |
| Cove 0.4.2 | 1080p60 VP9 | 720 | 720 | 720 | 718 | 11.98 s |
| Cove 0.4.2 | 4K60 H.264 | 720 | 720 | 699 | 684 | 11.97 s |
| Safari 27.3 | 1080p60 H.264 | 720 | 720 | 688 | 687 | 11.97 s |
| Safari 27.3 | 1080p60 VP9 | 720 | 720 | 720 | 716 | 11.98 s |
| Safari 27.3 | 4K60 H.264 | 720 | 720 | 691 | 691 | 11.97 s |

## WebGPU

Each frame runs two fixed JavaScript physics steps for 4,096 objects, uploads their displacements, runs a compute shader and draws 49,152 lit triangles into a 1920 × 1080 canvas. The test compares two rows of pixels from different frames to check for visible change. After a 1.2-second warmup it measures about 12 seconds of animation callbacks, waits for the GPU queue and checks for errors.

The p95 and p99 values are frame intervals in milliseconds. The last columns give average browser CPU across the stage and a single browser footprint after requesting cleanup. These measurements do not show peak GPU memory, utilization or physical scanout. This is one synthetic workload on one display, with no input latency, network or multiplayer simulation.

All runs reached 60 FPS. Lab 0.3.6 used about 26% of a core in the standalone stage, compared with about 19% in Cove 0.4.2 and 18% in Safari. Each Lab run reported a non-fallback adapter and 682 changed pixels.

| Browser | FPS | p95 ms | p99 ms | Over 25 ms | Changed pixels | CPU % | MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| Cove Lab 0.3.6 | 60 | 17.5 | 17.7 | 0 | 682 | 26.33 | 273.23 |
| Cove Lab 0.3.5 | 60 | 17.5 | 17.7 | 0 | 682 | 26.97 | 282.51 |
| Cove 0.4.2 | 60 | 17 | 18 | 0 | 682 | 18.68 | 138.36 |
| Safari 27.3 | 60 | 17 | 18 | 0 | 682 | 18.08 | 343.45 |
| Lab 0.3.6 + nine sites | 60 | 17.5 | 17.7 | 0 | 682 | 28.23 | 951.37 |
| Lab 0.3.5 + nine sites | 60 | 17.6 | 17.7 | 0 | 682 | 28.18 | 959.09 |

## Video and WebGPU together

With nine public sites open in the background, a smaller 1080p60 H.264 player overlays the WebGPU scene. One minute of video repeats the same 12-second test pattern five times in a single paced HTTP stream. The scene runs for 60 seconds after warmup. Both start together and are measured on their own clocks. The CPU column covers the combined browser workload.

| Browser | Video frames | Waits | Waiting ms | WebGPU FPS | p95 ms | Over 25 ms | CPU % |
|---|---:|---:|---:|---:|---:|---:|---:|
| Cove Lab 0.3.6 | 3600/3600 | 0 | 0 | 60 | 17.6 | 0 | 40.74 |
| Cove Lab 0.3.5 | 3600/3600 | 0 | 0 | 60 | 17.5 | 0 | 41.15 |

## What changed

The final build gives short-lived functions more time before V8 collects type feedback or optimizes them. It sets feedback, Maglev and TurboFan invocation thresholds to 24, 1,500 and 6,000. These are inputs to V8’s heuristics. They do not prescribe exact call counts. Moderately busy functions and extensions can take longer to reach optimized code. Loop optimization and WebAssembly settings remain untouched.

Chromium’s allocator can retain empty spans for reuse. This build requests a ring of 16 slots initially, 128 in the foreground and 16 in the background for eligible processes. This changes how much freed storage the allocator holds ready for another request. It does not cap live page memory. Frequent cycles of allocation and release can cost more CPU.

0.3.6 reduces how far Chromium looks ahead for content marked for lazy loading. On Chromium’s 4G connection class the image and frame margins are now 480 and 800 CSS pixels. The corresponding values are 960 and 1,600 pixels for unclassified connections. Slow-network defaults remain intact. A fast scroll can expose a placeholder for longer. A user who scrolls through the entire page may eventually request the same resources.

On a controlled page, 0.3.5 fetched all five resources immediately. Lab 0.3.6 fetched the visible image, the nearby lazy image and the explicitly eager image. The distant lazy image and frame arrived after scrolling. Both versions displayed all five by the end. That check verifies the behavior of the loading settings. It cannot isolate the contribution of each resource on the ten public sites.

GPUI uses a maximum of two Metal drawables for the controls, down from three. This reduces the pool’s capacity by one full-window surface. Actual residency depends on macOS. A busy controls layer may wait longer for a drawable. Chromium’s page compositor, video and WebGPU surfaces keep their own settings.

V8 still uses 0.3.5’s size preference, single reduction pass and 15-second initial reduction delay. The background timer policy is unchanged. No site was manually suspended, muted, filtered or discarded in the ten-site test. No GPU safety checks, sandbox or site isolation settings were relaxed.

## What the early tests showed

We first tested a build with just the loading and control surface changes. Two pairs in opposite orders gave opposite directions. Renderer CPU time fell from 9.647 to 9.455 seconds in the first pair and rose from 9.341 to 9.645 in the reverse pair. Their averages were 9.494 seconds for 0.3.5 and 9.550 for this first prototype. Median loaded memory averaged 880.9 and 879.1 MiB, respectively. This small change did not justify a CPU claim.

Shorter 45-second tests then compared JavaScript and allocator settings on the same 0.3.5 host. The two controls each used 8.43 renderer CPU seconds. Increasing the Maglev and TurboFan thresholds to 2,500 and 9,000 with the loading change gave 7.96 seconds. Changing the feedback threshold to 32 as well gave 7.83. The final combination with smaller allocation reserves and more moderate thresholds gave 7.74 seconds and 859.6 MiB at 45 seconds. A longer compilation delay paired with a smaller background reserve alone gave 7.76 seconds and 860.3 MiB. We preferred the milder thresholds for interactive use.

The short tests used endpoint readings at 0, 15, 25 and 45 seconds. They miss work by departed processes. They helped choose a candidate, with no attempt to isolate an exact saving per setting. The head-to-head results above use new processes and frequent sampling over the full window.

To check that V8 acted on the new settings, we ran the same 0.3.5 app twice with optimization tracing and changed only the three invocation thresholds between runs. Both profiles received all ten requests. We counted 1,356 completed compilation markers with the original settings and 628 with the new ones, down 54%. Fewer compilations can save CPU at startup, while less optimized code can cost more to run. This single diagnostic measures compilation activity and cannot determine how much of the cost shifted to script execution. Tracing was off for all timed comparisons.

## Each Lab run

We ran 0.3.5, 0.3.6, Cove 0.4.2, 0.3.6, 0.3.5, 0.3.5 and 0.3.6 in sequence. The first two pairs disagreed on renderer CPU, so we added the third. The tables keep all three. Each Lab trial has the same weight. All six disposable Lab histories contained the expected ten site titles. The Safari comparison ran later in its existing session, which included the finished local media test page.

During seconds 25–115 in the first pair, host CPU reached 2.806% for 0.3.5 and 1.284% for 0.3.6. We could not attribute those bursts to one cause. In the other two pairs hosts ranged from 0.286% to 0.366%. For those two pairs alone, renderer CPU averaged 9.297 seconds on 0.3.5 and 9.049 on 0.3.6. The first 15 seconds accounted for 7.456 and 7.325 seconds. The next 100 seconds added 1.841 and 1.724 seconds. Whole-browser CPU went from 15.035 to 14.849 seconds. These quieter runs suggest a modest benefit across both phases. The full set shows how easily activity can outweigh it.

Cove 0.4.2 varied too. During the first prototype comparison it used 728.4 MiB and 13.439 browser CPU seconds. In the final comparison it used 800.2 MiB and 14.354 CPU seconds. At 45 seconds the graphics process was about 112.6 MiB in the final run versus 21.1 MiB earlier. The page processes were about 20 MiB smaller. This means the gap between Lab and WebKit depends heavily on the run.

| Measurement | 0.3.6 first | 0.3.5 first | 0.3.6 repeat | 0.3.5 repeat | 0.3.6 third | 0.3.5 third | 0.3.6 mean | 0.3.5 mean |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Page CPU time · including short processes | 9.808 s | 9.315 s | 8.898 s | 9.131 s | 9.200 s | 9.463 s | 9.302 s | 9.303 s |
| Page load time on CPU · 0–15 s | 7.587 s | 7.247 s | 7.248 s | 7.405 s | 7.402 s | 7.507 s | 7.412 s | 7.386 s |
| Page CPU time · 15–115 s | 2.221 s | 2.069 s | 1.650 s | 1.726 s | 1.798 s | 1.956 s | 1.890 s | 1.917 s |
| Browser CPU time · including short processes | 17.035 s | 19.379 s | 14.780 s | 14.793 s | 14.917 s | 15.277 s | 15.577 s | 16.483 s |
| Browser load time on CPU · 0–15 s | 12.837 s | 13.064 s | 12.443 s | 12.328 s | 12.433 s | 12.604 s | 12.571 s | 12.666 s |
| Browser CPU time · 15–115 s | 4.198 s | 6.314 s | 2.336 s | 2.464 s | 2.484 s | 2.673 s | 3.006 s | 3.817 s |
| Footprint · 25–55 s | 868.7 MiB | 903.5 MiB | 842.0 MiB | 874.4 MiB | 856.5 MiB | 876.8 MiB | 855.7 MiB | 884.9 MiB |
| Footprint · 55–115 s | 862.6 MiB | 916.3 MiB | 836.8 MiB | 852.4 MiB | 843.2 MiB | 862.4 MiB | 847.5 MiB | 877.0 MiB |
| Host footprint · 25–55 s | 97.2 MiB | 110.5 MiB | 97.1 MiB | 102.7 MiB | 97.0 MiB | 103.1 MiB | 97.1 MiB | 105.4 MiB |
| Page-process footprint · 25–55 s | 676.5 MiB | 696.5 MiB | 663.3 MiB | 689.6 MiB | 675.3 MiB | 690.6 MiB | 671.7 MiB | 692.2 MiB |
| Average footprint · 15–115 s | 869.7 MiB | 917.8 MiB | 847.6 MiB | 869.2 MiB | 856.2 MiB | 873.8 MiB | 857.8 MiB | 886.9 MiB |
| Browser CPU · 25–115 s | 3.574% | 4.388% | 1.389% | 1.612% | 1.697% | 1.815% | 2.220% | 2.605% |
| Page CPU · 25–115 s | 1.640% | 1.144% | 0.894% | 1.043% | 1.149% | 1.241% | 1.228% | 1.143% |
| Host CPU · 25–115 s | 1.2840% | 2.8060% | 0.2860% | 0.3530% | 0.3660% | 0.3100% | 0.6453% | 1.1563% |
| Browser CPU time · sparse samples | 16.388 s | 18.719 s | 14.198 s | 14.202 s | 14.261 s | 14.662 s | 14.949 s | 15.861 s |
| Page CPU time · sparse samples | 9.161 s | 8.655 s | 8.315 s | 8.540 s | 8.544 s | 8.847 s | 8.673 s | 8.681 s |

## Per-phase CPU and timing

Percentages in this table use endpoint samples. Sparse estimates let readers compare the earlier method with the more frequent sampling used for the headline numbers. Local dispatch measures when the browser contacted the redirect server.

| Measurement | Cove Lab 0.3.6 | Cove Lab 0.3.5 | Cove 0.4.2 | Safari 27.3 |
|---|---:|---:|---:|---:|
| CPU · 0–15 s | 79.52% | 80.23% | 85.63% | 123.39% |
| CPU · 15–25 s | 9.88% | 14.53% | 0.78% | 5.48% |
| CPU · 25–55 s | 2.00% | 3.51% | 1.18% | 4.19% |
| CPU · 55–115 s | 2.33% | 2.15% | 1.69% | 3.14% |
| Page CPU · 0–15 s | 45.22% | 45.11% | 54.43% | 87.48% |
| Page CPU · 15–25 s | 7.65% | 8.69% | 0.15% | 3.32% |
| Page CPU · 25–55 s | 1.32% | 1.67% | 0.08% | 1.34% |
| Page CPU · 55–115 s | 1.18% | 0.88% | 0.12% | 1.03% |
| Preload CPU · 5–11 s | 2.36% | 2.25% | 0.32% | 0.01% |
| Host interrupt wakes per second | 4.51 | 6.80 | 10.72 | 9.75 |
| Last local request | 2,208 ms | 2,185 ms | 3,094 ms | 2,285 ms |
| Browser CPU time · sparse samples | 14.949 s | 15.861 s | 14.354 s | 22.256 s |
| Page CPU time · sparse samples | 8.673 s | 8.681 s | 8.316 s | 14.513 s |

## Measurement limits

Tests ran on December 23, 2026 on an Apple M1 Mac with 16 GiB of memory and macOS 27.3. Every Cove trial used a disposable profile. Lab ran the packaged Chromium host, GPUI and bundled workspace with the launcher flags for the stated version and a mock Keychain. Safari used its existing session. No personal tab titles or history were read.

After an 11-second pre-dispatch period, the first nine loopback URLs redirected to public destinations. Hacker News followed at two seconds. All ten local requests reached the server in each run. This confirms dispatch. It cannot verify every remote resource or quantify visual readiness. The cross-browser comparison starts immediately before requesting the pages and runs for 115 seconds. The separate launch comparison includes the first 11 seconds too. A CPU second is one second of work on a logical core. The WebKit WebContent and Chromium Renderer roles differ, so compare whole-browser numbers too.

We polled CPU about four times per second for the first 25 seconds, then every second. Each process contributes its observed CPU increase, including its last count before exiting. Work before the snapshot of the initial process set is excluded. A process can still exit before detection or between readings. The sparser method in prior reports loses more work when processes depart. Sampling overhead is outside the browser groups. For Chromium, page CPU includes renderers serving extensions and built-in browser pages. GPU utilization is not measured.

Physical footprint sums macOS process footprints in MiB. The loaded median covers 25, 35, 45 and 55 seconds. Late samples run from 55 to 115 seconds at ten-second intervals. The estimated 15–115 second average linearly interpolates between samples. Summed resident bytes can double count shared pages. Chromium includes the host and descendants. Safari and WebKit use macOS accounting groups. Live sites, connection state, system activity and the timing of garbage collection all vary. Short tests cannot establish battery life or performance during hours of use. Safari began at 340.3 MiB with 5 web-content processes and had 15 at 55 seconds. Existing session activity and cache reuse can affect Safari’s numbers.

## Reproduce the checks

[V8 tiering thresholds](https://github.com/v8/v8/blob/main/src/flags/flag-definitions.h), [PartitionAlloc configuration](https://github.com/chromium/chromium/blob/main/base/allocator/partition_alloc_features.cc), [Blink loading margins](https://github.com/chromium/chromium/blob/main/third_party/blink/renderer/core/frame/settings.json5) and [Metal drawable count](https://developer.apple.com/documentation/quartzcore/cametallayer/maximumdrawablecount) describe the engine controls. The playback test cross-checks [frames submitted for composition](https://developer.mozilla.org/en-US/docs/Web/API/HTMLVideoElement/requestVideoFrameCallback), reads [frame quality](https://developer.mozilla.org/en-US/docs/Web/API/HTMLVideoElement/getVideoPlaybackQuality) and waits for [GPU queue completion](https://developer.mozilla.org/en-US/docs/Web/API/GPUQueue/onSubmittedWorkDone).

See the [guide](README.md), [verification](VERIFICATION.md), [site list](tests/benchmark/urls.txt), [browser harness](tests/benchmark/bench.py) and [media harness](tests/benchmark/playback.py).
