# Ten live pages on Apple silicon

Across two runs per Lab build, 0.3.4 used 14.5% less host CPU and 19.9 MiB less physical memory with ten pages open. Host CPU moved from 5.4 to 4.6 times that of Cove 0.4.2. Most of the memory saving came from the host.

Whole-browser CPU rose 7.1% on average over seconds 25–115. Renderer CPU rose 12.1%. The first Lab pair showed higher overall CPU in 0.3.4 and the reverse-order pair showed lower overall CPU. Measured CPU time including loading rose from 14.81 to 15.84 seconds. These trials establish no overall CPU improvement.

Lab 0.3.4 used less total CPU and memory than Safari in this workload. Cove 0.4.2 had the lowest figures for both measures.

Safari began at 255.9 MiB with 3 web-content processes. All four browsers received the ten requests. The four-browser tables show the initial comparison. The repeat table includes the second Lab pair.

## Two runs of each Lab build

The two Lab builds ran again in reverse order after Safari. The Safari test pages stayed open. Each build used a fresh profile each time. Each mean gives equal weight to its two runs. The four-browser tables use the first run of each build. Two samples per build give a useful check on variability and cannot establish a typical effect across sites.

| Measurement | 0.3.4 first | 0.3.3 first | 0.3.4 repeat | 0.3.3 repeat | 0.3.4 mean | 0.3.3 mean |
|---|---:|---:|---:|---:|---:|---:|
| Host CPU · 25–115 s | 0.3740% | 0.4190% | 0.2850% | 0.3520% | 0.3295% | 0.3855% |
| Page CPU · 25–115 s | 2.202% | 1.713% | 1.561% | 1.643% | 1.881% | 1.678% |
| Browser CPU · 25–115 s | 2.874% | 2.402% | 2.023% | 2.171% | 2.448% | 2.287% |
| Browser CPU · 15–115 s | 3.082% | 2.669% | 2.544% | 2.452% | 2.813% | 2.560% |
| CPU · 55–115 s | 2.23% | 1.63% | 1.22% | 1.19% | 1.73% | 1.41% |
| CPU time · 0–115 s | 16.097 s | 15.172 s | 15.584 s | 14.454 s | 15.841 s | 14.813 s |
| Footprint · 25–55 s | 879.8 MiB | 895.6 MiB | 871.6 MiB | 895.6 MiB | 875.7 MiB | 895.6 MiB |
| Footprint · 55–115 s | 838.1 MiB | 881.0 MiB | 854.7 MiB | 882.0 MiB | 846.4 MiB | 881.5 MiB |
| Host footprint · 25–55 s | 103.2 MiB | 124.6 MiB | 101.4 MiB | 122.3 MiB | 102.3 MiB | 123.5 MiB |
| Page-process footprint · 25–55 s | 686.9 MiB | 688.3 MiB | 688.0 MiB | 691.9 MiB | 687.5 MiB | 690.1 MiB |

## Host and Start Page

The regular Mac window used to scan Chromium’s hidden frame every three seconds while active. It now checks the pinned action group directly. Updates to the workspace, a changed address, lost references and layout changes still trigger a full read. A 30-second fallback covers changes without an event. The action handler always resolves the current target. Private windows and windows waiting for the workspace connection retain their local checks.

A separate instrumented host timed its event-loop observer using thread CPU clocks. In the 32–52 second interval after installation, the earlier 0.3.3 diagnostic and the 0.3.4 candidate each recorded 135 callbacks with no GPUI changes. The number of full observer scans fell from six to zero. Observer CPU time fell from 18.8 to 3.6 ms. The comparison uses the earlier 0.3.3 diagnostic and a new candidate before the artwork change. Neither sample covers every source of host CPU.

The shared Start Page image decodes to 1,800 × 1,350 × 4 bytes, about 9.3 MiB before GPU storage. Five seconds after the last window leaves the Start Page, Lab removes the decoded image from its cache and asks GPUI to release its texture. Returning quickly cancels the pending cleanup. Returning later decodes the artwork again. The system decides when physical memory returns to the free pool.

## What changed in hidden tabs

Lab requests a 15-second grace period for eligible timers in pages hidden while loading. Chromium checks the page’s loading state at the visibility change. It applies separate defaults for already loaded pages. See [Blink’s timer policy](https://github.com/chromium/chromium/blob/main/third_party/blink/renderer/platform/scheduler/common/features.cc) and [page scheduler](https://github.com/chromium/chromium/blob/main/third_party/blink/renderer/platform/scheduler/main_thread/page_scheduler_impl.cc). Chromium keeps control of timer eligibility. Scripts that poll in the background can receive updates later.

A separate local page requested a callback every 100 ms. The worker selected the tab after 40 seconds. We counted callbacks from seconds 20 to 36 in the background and for 1.5 seconds on return.

| How the tab became hidden | Lab 0.3.4 hidden | Lab 0.3.3 hidden | Lab 0.3.4 on return | Lab 0.3.3 on return |
|---|---:|---:|---:|---:|
| Switched away before first contentful paint | 0 | 16 | 16 | 16 |
| Created directly in the background | 16 | 16 | 15 | 16 |

Each page loaded once and retained an unsaved edit without a freeze or discard. The second case showed no reduction during this interval. The test covers one kind of chained timer. It cannot predict every website’s behavior.

Lab also asks V8 to limit concurrent work during background garbage collection. Blink’s thresholds for strong cache retention are 4 MiB in total and 1 MiB per resource. These limits apply to optional cache retention. A live page can still use more memory. Reusing an evicted resource may require extra work. See [V8 collection options](https://github.com/v8/v8/blob/main/src/flags/flag-definitions.h) and [Blink cache settings](https://github.com/chromium/chromium/blob/main/third_party/blink/common/features.cc).

## CPU cost of earlier cleanup

Forcing earlier background memory cleanup saved more memory but increased CPU. In separate diagnostics, requesting cleanup after 15–30 seconds produced a footprint of 852.6 MiB at 45 seconds and averaged 8.29% renderer CPU over seconds 15–25. The candidate using cache limits and background collection changes used 904.4 MiB at 45 seconds and 2.90% renderer CPU over seconds 15–25. These runs used different host and renderer settings and preceded the artwork change. Lab leaves the background cleanup schedule at its normal setting. No site isolation or sandbox settings changed. The benchmarks used no manual tab discards, forced freezing or process limit.

## Checking the tradeoff

During the first 0.3.4 trial, the browser averaged 4.28% and 3.92% of a core in the two ten-second intervals from 65 to 85 seconds. Renderer footprint fell from 687.8 to 658.8 MiB in the same period. The counters show when the bursts occurred. They do not identify the cause. The first run averaged 2.874% whole-browser CPU over seconds 25–115 and the repeat averaged 2.023%. Lab 0.3.3 averaged 2.402% and 2.171% respectively.

After the repeats, we tested the new host and timer policy twice with the 0.3.3 V8 and cache settings. That candidate averaged 0.419% host CPU, 2.553% overall CPU, 891.8 MiB with the pages open and 15.51 CPU seconds including loading. We kept the build with the lower mean host CPU and loaded memory. The narrower candidate used slightly less CPU time including loading. Neither version improved average total CPU against Lab 0.3.3 in these trials.

The results describe this short workload. They cannot separate every engine setting from live-site changes, cache state or randomly timed cleanup. This is an experimental build and has no Apple notarization or automatic updates.

## Browser CPU

| Measurement | Cove Lab 0.3.4 | Cove Lab 0.3.3 | Cove 0.4.2 | Safari 27.3 |
|---|---:|---:|---:|---:|
| CPU · 0–15 s | 86.45% | 83.06% | 86.24% | 117.53% |
| CPU · 15–25 s | 4.96% | 5.07% | 1.27% | 8.42% |
| CPU · 25–55 s | 4.16% | 3.95% | 1.17% | 3.71% |
| CPU · 55–115 s | 2.23% | 1.63% | 0.91% | 2.93% |
| Browser CPU · 25–115 s | 2.874% | 2.402% | 0.998% | 3.194% |
| Browser CPU · 15–115 s | 3.082% | 2.669% | 1.026% | 3.717% |
| Host CPU · 25–115 s | 0.3740% | 0.4190% | 0.0710% | 0.6520% |
| Host CPU · 55–115 s | 0.390% | 0.430% | 0.074% | 0.650% |
| CPU time · 0–115 s | 16.097 s | 15.172 s | 14.028 s | 21.431 s |
| Median late ten-second CPU sample | 1.61% | 1.71% | 0.92% | 2.93% |
| Preload CPU · 5–11 s | 2.98% | 2.69% | 0.31% | 0.03% |
| CPU time · first 15 s | 13.01 s | 12.50 s | 13.00 s | 17.71 s |
| Host interrupt wakes per second | 3.07 | 3.23 | 3.81 | 70.33 |

## Memory

| Measurement | Cove Lab 0.3.4 | Cove Lab 0.3.3 | Cove 0.4.2 | Safari 27.3 |
|---|---:|---:|---:|---:|
| Starting footprint | 206.2 MiB | 200.9 MiB | 78.6 MiB | 255.9 MiB |
| Footprint · 25–55 s | 879.8 MiB | 895.6 MiB | 678.6 MiB | 1,277.9 MiB |
| Added footprint · 25–55 s | 673.6 MiB | 694.7 MiB | 600.0 MiB | 1,022.0 MiB |
| Footprint · 55–115 s | 838.1 MiB | 881.0 MiB | 677.6 MiB | 1,279.5 MiB |
| Host footprint · 25–55 s | 103.2 MiB | 124.6 MiB | 34.1 MiB | 94.6 MiB |
| Page-process footprint · 25–55 s | 686.9 MiB | 688.3 MiB | 583.6 MiB | 1,112.8 MiB |
| Summed RSS · 25–55 s | 2,601.1 MiB | 2,501.9 MiB | 1,709.3 MiB | 1,954.0 MiB |

## Page processes and dispatch

| Measurement | Cove Lab 0.3.4 | Cove Lab 0.3.3 | Cove 0.4.2 | Safari 27.3 |
|---|---:|---:|---:|---:|
| Page CPU · 0–15 s | 47.81% | 46.03% | 54.74% | 81.47% |
| Page CPU · 25–55 s | 3.54% | 3.28% | 0.03% | 0.91% |
| Page CPU · 55–115 s | 1.53% | 0.93% | 0.01% | 0.70% |
| Page CPU · 25–115 s | 2.202% | 1.713% | 0.014% | 0.773% |
| Page CPU · 15–115 s | 2.237% | 1.788% | 0.025% | 1.285% |
| Page CPU time · 55–115 s | 0.920 s | 0.557 s | 0.004 s | 0.423 s |
| Last local request | 2,222 ms | 2,196 ms | 2,960 ms | 2,358 ms |

## How to read these numbers

The final comparison repeated stock Lab 0.3.3 as the control. Its host includes Chromium’s main process, AppKit, the embedded GPUI window, the toolbar reader and navigation. WebKit delegates other work to different processes. Compare total CPU as well as the individual roles. CPU averages are weighted by the actual duration of each interval. The 25–115 s interval matches the earlier benchmark. The 15–115 s interval includes the transition after loading. The 0–115 s CPU time also includes the initial load.

The Mac ran macOS 27.3 on an Apple M1 with eight logical cores and 16 GiB of RAM. On December 22, 2026 we ran Lab 0.3.3, Lab 0.3.4, Cove 0.4.2 and Safari 27.3 in sequence. The Lab repeats followed Safari. Profiling and local checks ran separately. An earlier 0.3.3 control measured 0.348% host CPU and 2.168% browser CPU at 25–115 seconds, with 900.7 MiB at 25–55 seconds. It predates the 15–25 second CPU measurement and is excluded from the paired averages. No third-party extensions were added and no tabs were put to sleep in the comparison.

All Cove builds used disposable profiles. All Lab trials used the corresponding packaged engine host with its bundled workspace extension, GPUI and the mock test Keychain. Safari used the existing session. Its WebContent process count went from 3 to 13. Processes do not map one-to-one to tabs. Existing Safari work, cache state, reused processes and changing sites affect the comparison. Subtracting the baseline only estimates added memory. It cannot isolate the CPU used by ten new tabs.

Sampling started with an 11-second period before opening the pages. Nine local URLs redirected to public sites at the start and the tenth, Hacker News, followed two seconds later. The last request time measures dispatch to the loopback server. It does not measure how quickly the public pages rendered. Only disposable Cove profiles were queried for page titles. Safari tab contents were never read.

CPU is process CPU time divided by elapsed time. One logical core equals 100%. The host is a subset of the whole browser. Counters exclude processes which exited before the next sample. The CPU times are approximate, especially during loading. WebKit processes are grouped by macOS accounting group. Chromium includes the host and descendants, including the workspace bridge.

Footprint is the sum of macOS physical footprint counters at each sample. Settled memory uses the median at 25, 35, 45 and 55 seconds. Late memory uses the median at 55 through 115 seconds in ten-second steps. Summed resident memory can count shared pages multiple times. CPU windows cover elapsed time, so short bursts can raise an interval average.

See the [page list](tests/benchmark/urls.txt), [test harness](tests/benchmark/bench.py) and [verification notes](VERIFICATION.md).
