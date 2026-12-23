# Cove Lab 0.3.7 on Apple silicon

On the same ten sites, Cove Lab 0.3.7 used 6.38 seconds of page CPU with tracking protection enabled and 9.54 seconds with it off (−33.1%). With protection on, the browser used 10.51 CPU seconds in total and held 766.6 MiB after loading. Lab 0.3.6 used 15.22 seconds and 858.1 MiB.

Both trials with blocking on saved page CPU during loading and again after second 15. Including launch, page CPU changed from 9.79 to 6.63 seconds (−32.3%). The saving comes primarily from running fewer third-party scripts. The off control used 9.54 page CPU seconds against 9.44 on 0.3.6. These results do not show a general speedup in the JavaScript engine. A site that loads none of the listed scripts may see little change.

## Ten public sites

Lab and Cove 0.4.2 each ran twice per configuration, with equal weight for each trial. Safari ran once in its existing session. The second column of results uses the same 0.3.7 app with its profile switch off. Whole-browser CPU includes page CPU. Each second is one logical core for one second. Lower CPU time means less processor work and does not directly measure how quickly a page became usable.

| Measurement | Lab 0.3.7 | 0.3.7 off | Lab 0.3.6 | Cove 0.4.2 | Safari 27.3 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Page CPU time · including short processes | 6.382 s | 9.536 s | 9.436 s | 11.044 s | 14.166 s |
| Page load time on CPU · 0–15 s | 5.156 s | 7.432 s | 7.470 s | 10.155 s | 12.857 s |
| Page CPU time · 15–115 s | 1.225 s | 2.104 s | 1.966 s | 0.889 s | 1.308 s |
| Browser CPU time · including short processes | 10.506 s | 15.537 s | 15.215 s | 17.670 s | 22.787 s |
| Browser load time on CPU · 0–15 s | 8.812 s | 12.793 s | 12.561 s | 15.490 s | 18.618 s |
| Browser CPU time · 15–115 s | 1.695 s | 2.744 s | 2.654 s | 2.181 s | 4.168 s |
| Full-session mean page CPU | 5.547% | 8.289% | 8.202% | 9.597% | 12.310% |
| Full-session mean browser CPU | 9.132% | 13.504% | 13.225% | 15.356% | 19.802% |
| Page CPU · 25–115 s | 0.739% | 1.477% | 1.282% | 0.628% | 1.007% |
| Browser CPU · 25–115 s | 1.099% | 1.954% | 1.754% | 1.937% | 3.868% |
| Host CPU · 25–115 s | 0.2490% | 0.3020% | 0.2665% | 0.1205% | 0.6090% |
| Host interrupt wakes per second | 2.65 | 4.38 | 2.79 | 7.23 | 70.52 |

## Memory and startup

| Measurement | Lab 0.3.7 | 0.3.7 off | Lab 0.3.6 | Cove 0.4.2 | Safari 27.3 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Starting footprint | 198.2 MiB | 201.7 MiB | 197.2 MiB | 96.4 MiB | 486.7 MiB |
| Footprint · 25–55 s | 766.6 MiB | 862.5 MiB | 858.1 MiB | 813.7 MiB | 1,535.6 MiB |
| Added footprint · 25–55 s | 568.4 MiB | 660.8 MiB | 660.9 MiB | 717.2 MiB | 1,048.9 MiB |
| Footprint · 55–115 s | 756.7 MiB | 842.7 MiB | 850.5 MiB | 811.6 MiB | 1,534.0 MiB |
| Page-process footprint · 25–55 s | 591.8 MiB | 679.7 MiB | 680.3 MiB | 708.3 MiB | 1,344.7 MiB |
| Host footprint · 25–55 s | 96.7 MiB | 100.6 MiB | 96.6 MiB | 36.4 MiB | 104.7 MiB |
| Peak sampled footprint | 844.6 MiB | 1,001.6 MiB | 1,002.1 MiB | 821.5 MiB | 1,559.7 MiB |
| Page CPU before dispatch | 0.247 s | 0.292 s | 0.355 s | 0.328 s | — |
| Browser CPU before dispatch | 1.646 s | 1.796 s | 1.906 s | 1.014 s | — |
| Page CPU with launch | 6.628 s | 9.828 s | 9.790 s | 11.372 s | — |
| Browser CPU with launch | 12.153 s | 17.333 s | 17.121 s | 18.684 s | — |

Compared with Lab 0.3.6, the new default saved 91.5 MiB in loaded physical footprint (−10.7%). The ten pages added 568.4 MiB over the new Lab baseline, 717.2 MiB over the WebKit preview baseline and 1048.9 MiB in Safari. Safari was already running, so it has no separate launch figure.

## Individual runs

| Test order | Page CPU | Browser CPU | Loaded MiB | Late MiB | Host CPU, 25–115 s | Page processes at 55 s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1. Lab 0.3.6 | 9.296 s | 15.050 s | 858.2 | 851.8 | 0.2950% | 15 |
| 2. Lab 0.3.7 | 6.229 s | 10.404 s | 763.6 | 759.1 | 0.2670% | 13 |
| 3. 0.3.7 off | 9.338 s | 15.390 s | 864.0 | 841.0 | 0.3260% | 15 |
| 4. Cove 0.4.2 | 14.250 s | 22.022 s | 915.7 | 912.9 | 0.1180% | 11 |
| 5. 0.3.7 off | 9.735 s | 15.683 s | 861.0 | 844.3 | 0.2780% | 15 |
| 6. Lab 0.3.7 | 6.534 s | 10.609 s | 769.7 | 754.4 | 0.2310% | 13 |
| 7. Lab 0.3.6 | 9.576 s | 15.380 s | 858.0 | 849.2 | 0.2380% | 15 |
| 8. Cove 0.4.2 | 7.837 s | 13.318 s | 711.6 | 710.4 | 0.1230% | 11 |
| 9. Safari 27.3 | 14.166 s | 22.787 s | 1535.6 | 1534.0 | 0.6090% | 15 |

Cove 0.4.2 varied substantially. It used 14.25 and 7.84 page CPU seconds, with loaded footprints of 915.7 and 711.6 MiB. The second run was added to check the unusually high first result. We kept both. Both protected Lab runs used less page CPU than either WebKit trial. The second WebKit run used less memory and its page processes did very little work after loading. The WebKit host also averaged less CPU from 25 to 115 seconds (0.120% compared with 0.249% in Lab). This sample does not identify a specific cause for WebKit’s variation.

Lab and Cove used disposable profiles. All ten requests reached the redirect server for each trial. Both apps recorded the expected ten distinct titles. A redirect can produce duplicate history entries. Safari received all ten redirects. It had 5 web content processes before dispatch and 15 at 55 seconds. We did not inspect personal tabs or history. No browser was required to render an identical set of ads, and default site and privacy behavior differ. The off control is the closer comparison for sites that rely on these scripts.

## Why the 54% figure did not predict CPU

The earlier 54% reduction was a count of completed optimizing compiler markers, from 1,356 to 628. Counting a short compilation and a long one equally obscured the cost. V8 also has to make bytecode, parse the script, run it and manage its memory. In the new diagnostic, changing only the three [V8 invocation thresholds](https://github.com/v8/v8/blob/main/src/flags/flag-definitions.h) cut optimizer time by about 0.22 CPU seconds. The number of Ignition compilation events fell only 1.1%. Execution time rose slightly in this pair. The gain was small relative to run-to-run variation and the other work on the page.

| Renderer trace | Original thresholds | 0.3.6 | 0.3.7 default |
| --- | ---: | ---: | ---: |
| V8.Maglev.CodeAssembly | 1,384 | 654 | 369 |
| V8.CompileIgnition | 45,029 | 44,538 | 25,787 |
| V8.CompileCode | 39,502 | 39,330 | 22,346 |
| EvaluateScript | 311 | 310 | 226 |
| Optimizer | 378.2 ms | 160.3 ms | 92.7 ms |
| JS compile+parse | 2,413.0 ms | 2,214.1 ms | 1,222.1 ms |
| JS execution scopes | 1,768.3 ms | 1,802.8 ms | 1,054.7 ms |
| GC | 695.0 ms | 652.5 ms | 490.5 ms |
| DOM | 754.4 ms | 672.6 ms | 751.6 ms |

The two busiest page renderers included Google Tag Manager, Meta Pixel and advertising scripts among their largest script evaluations. The new default prevents selected third-party script requests before their code can run. In the protected trace, script evaluations went from 310 to 226 and the measured parse and compilation scopes went from 2.21 to 1.22 CPU seconds. The trace cannot assign all renderer work to individual websites or vendors.

The original-threshold and 0.3.6 traces used the same 0.3.6 host. The third used 0.3.7. Each started tracing at launch for 31 seconds, dispatching nine sites at 11 seconds and the tenth at 13 seconds. The first four rows are counts of completed events with positive duration, including nested events. For time we charged each thread interval once to the innermost measured event. The groups are estimates based on event names and thread timestamps. They omit uninstrumented work. Trace collection itself costs CPU. None of the timed comparisons used tracing.

We also screened three V8 changes in short unfiltered tests. The two controls used 8.19 and 8.14 renderer seconds over 25 seconds. Earlier feedback allocation used 8.14, a 4 MiB semi-space setting in place of the size preference used 8.10 and limiting concurrent marking to two workers used 8.20. These differences were too small to justify changing the shipping V8 settings.

### What changes for regular browsing

Seventeen bundled [Chromium network rules](https://developer.chrome.com/docs/extensions/reference/api/declarativeNetRequest) cover selected third-party tracking and ad auction scripts. The rules skip media requests, page navigations and first-party scripts. Chromium stores the settings per profile. Private windows run without the extension. Some sites depend on tag managers for other features. In Preferences (⌘,), choose **Allow on** for the current host, confirm the host and its subdomains, then reload. Use **Remove exception** there to enable protection again.

## Why 4K waited near the start

The 12-second 3840 × 2160 H.264 clip targets 24 Mbit/s but its opening frames arrive in a burst. The MP4 sample sizes put the first 13 frames at 1.505 MB. Sending those bytes continuously at 40 Mbit/s takes about 301 ms. Frame 13 is due at 200 ms, a 101 ms difference before accounting for the server’s first chunk. Playback on the old build sometimes caught up with the decoded queue almost immediately. The element still reported buffered media during a wait. A repeat at 80 Mbit/s removed the wait with the old target. The evidence points to startup timing and does not establish a sustained bandwidth or decoder limit.

We used Chromium’s [video queue settings](https://github.com/chromium/chromium/blob/main/media/renderers/video_renderer_impl.h) and [media tuning option](https://github.com/chromium/chromium/blob/main/media/base/tuneable.cc) to raise the initial target from four to six frames. The tradeoff is more startup buffering for eligible videos, including lower resolutions. Extra buffered frames can cost memory. Codec, dimensions, bitrate, acceleration, WebGPU settings and process isolation stayed the same.

| Initial target, frames | Trials | Median playing event, ms | Waits | Total wait, ms |
| --- | ---: | ---: | ---: | ---: |
| 4 | 1 | 133.6 | 1 | 52.8 |
| 6 | 3 | 157.0 | 0 | 0 |
| 7 | 3 | 182.7 | 0 | 0 |
| 8 | 1 | 209.1 | 0 | 0 |
| 4 at 80 Mbit/s | 1 | 124.1 | 0 | 0 |

The initial sweep used the earlier host with temporary settings. Six frames was the smallest tested change that passed all three checks. Seven and eight also passed but delayed the playing event further.

| Standalone 4K check | First frame callback, ms | Playing, ms | Waits | Wait, ms | Frames of 720 | FPS | Median MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Lab 0.3.6 | 105.1 | 120.4 | 1 | 93.1 | 718 | 59.36 | 267.5 |
| Lab 0.3.7 | 108.5 | 156.6 | 0 | 0 | 719 | 59.91 | 266.1 |
| Lab 0.3.7 + nine sites | 45.6 | 157.6 | 0 | 0 | 720 | 59.99 | 883.7 |

The old package paused 98.6 ms into playback for 93.1 ms. The new package started playback 36.2 ms later and ran at 59.91 FPS with no wait. The first frame callback moved by only 3.4 ms. These measurements use the standalone check. In the separate three-clip comparison with callbacks on every frame, the 0.3.6 wait was 85.7 ms and 0.3.7 again had no wait. A frame callback and the playing event describe different events. Neither measures the exact moment a pixel reached the display.

The standalone check requires a visible page, all 720 frames accounted for, at least 59 delivered FPS and zero waits after the initial playing event. The footprint here is the median of samples taken every half second. Each row used a separate disposable profile.

## Streaming and WebGPU across browsers

| Browser | 60 Hz source | Playing, ms | Waits | Wait, ms | Played/total | Presented | FPS | CPU % |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Lab 0.3.7 | 1080p H.264 | 147.4 | 0 | 0 | 719/720 | 720 | 59.91 | 22.70 |
| Lab 0.3.6 | 1080p H.264 | 140.4 | 0 | 0 | 719/720 | 720 | 59.91 | 22.40 |
| Cove 0.4.2 | 1080p H.264 | 658 | 0 | 0 | 718/720 | 681 | 59.71 | 18.48 |
| Safari 27.3 | 1080p H.264 | 640 | 0 | 0 | 718/720 | 687 | 59.71 | 19.18 |
| Lab 0.3.7 | 1080p VP9 | 77 | 0 | 0 | 720/720 | 720 | 59.99 | 22.37 |
| Lab 0.3.6 | 1080p VP9 | 58.2 | 0 | 0 | 719/720 | 719 | 59.91 | 21.29 |
| Cove 0.4.2 | 1080p VP9 | 80 | 0 | 0 | 720/720 | 720 | 60.02 | 29.40 |
| Safari 27.3 | 1080p VP9 | 87 | 0 | 0 | 720/720 | 720 | 60.03 | 28.14 |
| Lab 0.3.7 | 4K H.264 | 156.7 | 0 | 0 | 719/720 | 719 | 59.91 | 23.04 |
| Lab 0.3.6 | 4K H.264 | 118.3 | 1 | 85.7 | 719/720 | 720 | 59.49 | 24.32 |
| Cove 0.4.2 | 4K H.264 | 619 | 0 | 0 | 719/720 | 680 | 59.5 | 19.01 |
| Safari 27.3 | 4K H.264 | 626 | 0 | 0 | 719/720 | 694 | 59.51 | 18.21 |

These separate trials ran the three silent 12-second clips in sequence with frame callbacks enabled in every browser. The HTTP server paced each range response at 16 Mbit/s for 1080p and 40 Mbit/s for 4K. The 1080p targets were 8 Mbit/s. The browsers can make independent range requests. The loopback test cannot simulate congestion, adaptive streaming, site-specific player code, audio synchronization or DRM.

Each clip has 720 encoded frames. Played frames equal the quality counter total less its reported drops. Presented is the highest compositor submission count observed by the video frame callback. All quality counters reached 720. The compositor counts differ, particularly on WebKit. The player’s counters cannot establish how many distinct frames reached the physical display. CPU is the whole browser’s sampled percentage of a logical core during the stage. Safari retained the public sites from its ten-page trial, so its CPU and footprint include more background work than the fresh Cove profiles.

### 1080p WebGPU

| Browser | FPS | p95, ms | p99, ms | Over 25 ms | Changed pixels | CPU % | End MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Lab 0.3.7 | 60 | 17.6 | 17.7 | 0 | 682 | 27.77 | 277.57 |
| Lab 0.3.6 | 60 | 17.5 | 17.7 | 0 | 682 | 27.67 | 275.74 |
| Cove 0.4.2 | 60 | 18 | 18 | 0 | 682 | 18.70 | 140.8 |
| Safari 27.3 | 60 | 18 | 18 | 0 | 682 | 18.22 | 195.05 |

All four runs reached 60 FPS with no intervals over 25 ms. Lab 0.3.7 used 27.8% CPU for this scene, compared with 18.70% for Cove 0.4.2 and 18.22% for Safari. Lab also used more CPU for 4K H.264 playback (23.04% against 19.01% and 18.21%). VP9 went the other way. Lab used 22.37% versus 29.40% and 28.14%. These CPU measurements include helpers and exclude work performed on the GPU itself.

The page updates JavaScript physics, runs GPU compute and draws 4,096 moving objects with 49,152 triangles per frame. Two row readbacks must differ. The test collects animation frame intervals for 12 seconds after a 1.2-second warmup and waits for the queue. FPS is the animation callback rate. Long intervals, the 95th and 99th percentiles, and CPU help distinguish browsers that all reach the refresh limit. This test cannot predict game input lag, high-refresh performance or compatibility with every game.

### One minute of simultaneous 4K60 and WebGPU

| With nine sites | WebGPU FPS | p99, ms | Over 25 ms | Video frames of 3,600 | Waits | Wait, ms | Video FPS | CPU % | End MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Lab 0.3.7 | 60 | 17.7 | 0 | 3600 | 0 | 0 | 60 | 41.11 | 861.24 |
| Lab 0.3.6 | 60 | 18.3 | 0 | 3599 | 1 | 80 | 59.9 | 42.14 | 953.96 |

With nine sites in the background, Lab 0.3.7 rendered the WebGPU scene at 60 FPS and played 3,600 of 3,600 4K frames with 0 waits over one minute. The 0.3.6 run had a single 80 ms pause and played 3,599 frames. Both versions held 60 FPS in the scene. The video is decoded at 3840 × 2160 and shown as a smaller overlay. It repeats the 12-second source five times in one stream. Both activities start together, then the scene runs for 60 seconds after warmup. The CPU measurements cover the combined browser workload.

## Method

December 23, 2026 on an Apple M1 Mac with 16 GiB and macOS 27.3. Lab used the pinned Chromium 159.0.8154.112 host, native GPUI panels, a mock Keychain in the temporary profile and the launch options of the indicated package. The unfiltered fixture used a temporary copy of the extension and verified the profile-wide exception with Chromium’s matcher before opening any sites. No other content filters were added. The Lab harness enabled no new tab suspension, background throttling or renderer limit for these tests.

All browsers received Apple, BBC News, the Rust repository on GitHub, MDN JavaScript, NASA, Python, Yosemite National Park, the Rust website and Wikipedia first. Hacker News followed two seconds later. Each trial ran sequentially for 115 seconds from dispatch, following an 11-second baseline. The headline CPU measures track Chromium renderer or WebKit web-content processes and the whole browser group. They poll about four times a second through second 25, then once per second, retaining last-known readings when processes exit. Very short-lived processes or work between the last sample and exit can be missed. The phase percentages use boundary snapshots and can miss more work than cumulative CPU time.

Loaded memory is the median of summed macOS physical footprints at seconds 25, 35, 45 and 55. The late median uses ten-second samples from 55 through 115. The peak is the largest sample after dispatch. Safari and WebKit use macOS accounting groups. Lab uses the host and its process tree. One existing Safari session, cache state, ads, network timing, system activity and garbage collection all limit comparisons. This small sample cannot establish battery life, overall engine speed or memory retention during a full workday.

## Should this replace main?

Keep the Chromium build on the experimental branch. The CPU and playback results justify wider testing with disposable data. Before making it the default, build and test a signed update path with rollback protection, rehearse timely Chromium upgrades, add CI for the native host and verify profile migration and recovery. Test site compatibility, sign-in popups, passkeys, hardware keys, password managers, permission prompts, private windows and protected streaming on the actual Lab package. Run longer mixed workloads on additional Macs and resolve the native host plan for Windows and Linux.

Lab has a local signature only. It has no Developer ID, Apple notarization or automatic security updates. The WebKit update feed does not deliver Lab builds. The current workflows still target the WebKit application. No branch promotion or release is part of this comparison.

See the [guide](README.md), [verification notes](VERIFICATION.md) and [release readiness checklist](READINESS.md).
