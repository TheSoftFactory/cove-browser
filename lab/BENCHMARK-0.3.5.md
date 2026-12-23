# Ten live pages on Apple silicon

Lab 0.3.5 released memory sooner. At 25 seconds it used 890 MiB, down from 941 MiB in 0.3.4. Between seconds 25 and 55 the two builds were within 1 MiB. The later median increased by 8.4 MiB. The estimated 15–115 second average declined from 887.3 to 884.6 MiB.

Across two runs per build, page CPU dropped 41.8% over seconds 25–115. Much of the cleanup moved into seconds 15–25. Including that interval, page CPU dropped 6.2% and whole-browser CPU dropped 9.6%. Over the final minute alone, page CPU edged up from 0.77% to 0.82%.

Including loading, page CPU time rose from 8.90 to 9.00 seconds and browser CPU time rose from 15.57 to 15.71 seconds. With only two runs per build, these results show no convincing reduction in full-session CPU cost.

Cove 0.4.2 recorded the lowest physical footprint and whole-browser CPU. Lab 0.3.5 averaged 1.526% whole-browser CPU at seconds 25–115, between Cove 0.4.2 at 1.131% and Safari at 3.360%. Both WebKit browsers had lower page-process CPU than Lab in that interval. Process roles differ across engines.

Safari began at 233.3 MiB with 3 web-content processes. All four browsers received the ten requests. The four-browser tables use the first run of each browser. The repeat table includes the second Lab pair.

## Two runs of each Lab build

We reversed the order for the second Lab pair. Each build used a fresh profile each time. Each mean gives equal weight to its two runs. The four-browser tables use the first run of each build. Two samples per build give a useful check on variability and cannot establish a typical effect across sites.

| Measurement | 0.3.5 first | 0.3.4 first | 0.3.5 repeat | 0.3.4 repeat | 0.3.5 mean | 0.3.4 mean |
|---|---:|---:|---:|---:|---:|---:|
| Page CPU · 25–115 s | 1.056% | 1.869% | 0.925% | 1.534% | 0.990% | 1.702% |
| Page CPU · 15–25 s | 8.52% | 2.47% | 7.60% | 3.06% | 8.06% | 2.77% |
| Page CPU · 25–55 s | 1.49% | 3.90% | 1.18% | 3.25% | 1.34% | 3.57% |
| Page CPU · 55–115 s | 0.84% | 0.85% | 0.80% | 0.68% | 0.82% | 0.77% |
| Page CPU · 15–115 s | 1.802% | 1.929% | 1.592% | 1.688% | 1.697% | 1.808% |
| Page CPU time · 0–115 s | 9.163 s | 9.105 s | 8.833 s | 8.701 s | 8.998 s | 8.903 s |
| Host CPU · 25–115 s | 0.2640% | 0.3120% | 0.4230% | 0.5500% | 0.3435% | 0.4310% |
| Browser CPU · 25–115 s | 1.505% | 2.372% | 1.547% | 2.309% | 1.526% | 2.341% |
| Browser CPU · 15–115 s | 2.524% | 2.607% | 2.411% | 2.854% | 2.468% | 2.730% |
| CPU · 55–115 s | 1.25% | 1.31% | 1.44% | 1.52% | 1.34% | 1.42% |
| CPU time · 0–115 s | 15.947 s | 15.461 s | 15.480 s | 15.676 s | 15.714 s | 15.569 s |
| Footprint · 25 s | 885.0 MiB | 941.9 MiB | 895.6 MiB | 940.6 MiB | 890.3 MiB | 941.3 MiB |
| Footprint · 25–55 s | 879.0 MiB | 885.5 MiB | 891.2 MiB | 883.4 MiB | 885.1 MiB | 884.4 MiB |
| Footprint · 55–115 s | 868.9 MiB | 871.6 MiB | 882.9 MiB | 863.4 MiB | 875.9 MiB | 867.5 MiB |
| Average footprint · 15–115 s | 878.9 MiB | 888.5 MiB | 890.3 MiB | 886.1 MiB | 884.6 MiB | 887.3 MiB |
| Host footprint · 25–55 s | 101.7 MiB | 107.3 MiB | 105.4 MiB | 103.4 MiB | 103.6 MiB | 105.3 MiB |
| Page-process footprint · 25–55 s | 694.6 MiB | 692.7 MiB | 702.1 MiB | 695.6 MiB | 698.4 MiB | 694.1 MiB |

## Why renderer CPU rose in 0.3.4

The previous comparison showed renderer CPU rising from 1.678% to 1.881% of a core at seconds 25–115. Breaking the earlier measurements into two periods changes the picture. During seconds 25–55, 0.3.4 actually averaged 3.309% against 3.361% in 0.3.3. The difference came later. Over seconds 55–115 the mean rose from 0.837% to 1.168%. The two 0.3.4 runs differed considerably, at 1.534% and 0.801%.

We repeated the workload with one-second process counters and V8 collection logs. Two effects matter.

- At 31–34 seconds after dispatch, eight renderers each spent over 22 ms of CPU within a one-second sample and released memory. In the same run, incremental mark-compact events appeared at roughly 30–31 seconds of isolate age. One heap fell from 22.4 to 18.9 MB. This repeatable burst also occurred with the single-thread override removed. It helps explain the cost of maintaining a lower footprint.
- Later cleanup varied. In a separate diagnostic, one renderer spent 133 ms of CPU in the second ending at 75 seconds and its footprint fell 10.9 MiB. V8 reported memory pressure in that process. [Blink schedules background memory purges with a randomized delay](https://github.com/chromium/chromium/blob/main/third_party/blink/renderer/platform/scheduler/main_thread/memory_purge_manager.cc). This is consistent with occasional bursts. We lack collection traces from the original comparison, so we cannot attribute the entire historical increase to a particular change.

## Choosing the memory policy

| Diagnostic using the 0.3.4 host | Page CPU 15–25 s | Page CPU 25–35 s | Median browser footprint 36–55 s |
|---|---:|---:|---:|
| Original settings | 2.56% | 7.35% | 891.0 MiB |
| Let V8 choose parallelism | 1.54% | 6.74% | 881.2 MiB |
| Disable incremental background marking | 1.68% | 1.66% | 954.0 MiB |
| Disable incremental marking and request earlier pressure cleanup | 7.03% | 7.21% | 845.9 MiB |
| Start the reducer after 12 seconds | 3.68% | 1.90% | 896.3 MiB |

Each diagnostic used a fresh test profile. These single runs include tracing overhead and variation in public pages. Disabling incremental marking gave back roughly 63 MiB of savings. Requesting earlier pressure cleanup took substantial CPU across two intervals. We rejected both. No diagnostic logging is enabled in the packaged app.

Lab 0.3.5 lets V8 choose collection parallelism. It retains size optimization, one reducer pass and the 4 MiB / 1 MiB Blink cache retention thresholds from 0.3.4. Newly eligible heaps can begin reduction at 15 seconds, halfway through the previous delay. That gives loading more time than the 12-second probe. The setting also applies to foreground isolates. V8 decides when to collect. See [V8’s reducer state machine](https://github.com/v8/v8/blob/main/src/heap/memory-reducer.cc) and [collection defaults](https://github.com/v8/v8/blob/main/src/flags/flag-definitions.h).

**Some CPU work moved earlier.** Read the 15–25 second interval and the full 0–115 second CPU time alongside the 25–115 second average. The latter alone overstates savings. We kept the previous host changes, site isolation, sandbox and normal tab lifetime policy.

## Pages opened directly in the background

The workspace used to request a complete list of windows and tabs after almost every background title change. Lab now groups title and loading updates from inactive, unsplit web pages under one two-second deadline. More changes cannot extend the deadline. An activation, navigation, split, pin or audio event takes the normal 85 ms path. Stale reads cannot overwrite newer state.

Chromium retains control of page timers. Its [scheduler](https://github.com/chromium/chromium/blob/main/third_party/blink/renderer/platform/scheduler/main_thread/page_scheduler_impl.cc) checks loading state when a page enters the background. The [grace period](https://github.com/chromium/chromium/blob/main/third_party/blink/renderer/platform/scheduler/common/features.cc) can differ for a tab created hidden. The earlier 15-second timer setting remains in place and is independent of V8’s memory reducer.

A local tab created hidden requested a 100 ms timer. It spent 12 ms on each poll after an initial delay and changed its title repeatedly between seconds 4 and 36.

| Local page opened hidden | 0.3.5 | 0.3.4 |
|---|---:|---:|
| Title changes | 32 | 31 |
| Workspace reads over seconds 3–40 | 13 | 31 |
| Timer callbacks over seconds 20–36 | 16 | 16 |
| Elapsed ms in polling loop over seconds 20–36 | 197 | 193 |
| Callbacks in 1.5 s after selection | 16 | 16 |

Both versions loaded the page once, retained the draft and reported the current title in the worker’s snapshot 400 ms after selection. Neither froze nor discarded the page. The saving comes from fewer workspace reads. Each version delivered 16 callbacks during the measurement interval. A separate local page switched out before first paint recorded one callback at seconds 20–36 in 0.3.5 and 16 in the first 1.5 seconds on return.

## Nine sites opened in the background

In a separate pair, a temporary extension created nine web tabs with the active flag set to false. It navigated the original tab to Hacker News after two seconds. At about 107 seconds it checked that all ten web tabs remained present and undiscarded with only the original tab active. We counted full workspace reads from dispatch to that check. These are single runs and use a different launch path from the main comparison.

| Separate test | 0.3.5 | 0.3.4 |
|---|---:|---:|
| Page CPU · 25–115 s | 1.095% | 1.784% |
| Page CPU · 15–25 s | 8.32% | 2.34% |
| Page CPU · 15–115 s | 1.818% | 1.840% |
| Page CPU time · 0–115 s | 8.916 s | 8.707 s |
| Browser CPU · 25–115 s | 1.563% | 2.305% |
| CPU time · 0–115 s | 15.105 s | 14.724 s |
| Footprint · 25 s | 833.6 MiB | 878.8 MiB |
| Footprint · 25–55 s | 827.6 MiB | 826.6 MiB |
| Footprint · 55–115 s | 813.2 MiB | 813.5 MiB |
| Average footprint · 15–115 s | 826.0 MiB | 829.7 MiB |
| Workspace reads | 8 | 16 |

Full workspace reads fell from 16 to 8. Renderer CPU fell from 1.784% to 1.095% over seconds 25–115 and from 1.840% to 1.818% over seconds 15–115. Including loading, renderer time rose from 8.71 to 8.92 seconds. The two loaded footprints were within 1 MiB of each other. This pair reused the original front tab and had one fewer renderer at 55 seconds than the regular Lab comparison. Compare versions within the same launch method.

## Browser CPU

| Measurement | Cove Lab 0.3.5 | Cove Lab 0.3.4 | Cove 0.4.2 | Safari 27.3 |
|---|---:|---:|---:|---:|
| CPU · 0–15 s | 89.17% | 85.41% | 83.08% | 119.84% |
| CPU · 15–25 s | 11.70% | 4.72% | 1.51% | 2.59% |
| CPU · 25–55 s | 2.03% | 4.50% | 1.30% | 3.13% |
| CPU · 55–115 s | 1.25% | 1.31% | 1.04% | 3.48% |
| Browser CPU · 25–115 s | 1.505% | 2.372% | 1.131% | 3.360% |
| Browser CPU · 15–115 s | 2.524% | 2.607% | 1.169% | 3.283% |
| Host CPU · 25–115 s | 0.2640% | 0.3120% | 0.0670% | 0.9940% |
| Host CPU · 55–115 s | 0.256% | 0.293% | 0.057% | 1.110% |
| CPU time · 0–115 s | 15.947 s | 15.461 s | 13.690 s | 21.349 s |
| Median late ten-second CPU sample | 1.31% | 1.23% | 1.14% | 2.94% |
| Preload CPU · 5–11 s | 3.91% | 2.58% | 0.27% | 0.05% |
| CPU time · first 15 s | 13.42 s | 12.85 s | 12.52 s | 18.07 s |
| Host interrupt wakes per second | 2.72 | 2.83 | 3.60 | 72.27 |

## Memory

| Measurement | Cove Lab 0.3.5 | Cove Lab 0.3.4 | Cove 0.4.2 | Safari 27.3 |
|---|---:|---:|---:|---:|
| Starting footprint | 205.7 MiB | 203.6 MiB | 79.5 MiB | 233.3 MiB |
| Footprint · 25 s | 885.0 MiB | 941.9 MiB | 687.2 MiB | 1,112.0 MiB |
| Footprint · 25–55 s | 879.0 MiB | 885.5 MiB | 685.5 MiB | 1,110.0 MiB |
| Added footprint · 25–55 s | 673.3 MiB | 681.8 MiB | 606.0 MiB | 876.7 MiB |
| Footprint · 55–115 s | 868.9 MiB | 871.6 MiB | 682.8 MiB | 1,107.8 MiB |
| Average footprint · 15–115 s | 878.9 MiB | 888.5 MiB | 684.4 MiB | 1,109.2 MiB |
| Host footprint · 25–55 s | 101.7 MiB | 107.3 MiB | 33.4 MiB | 96.5 MiB |
| Page-process footprint · 25–55 s | 694.6 MiB | 692.7 MiB | 591.8 MiB | 928.7 MiB |
| Summed RSS · 25–55 s | 2,593.2 MiB | 2,588.0 MiB | 1,718.2 MiB | 1,876.9 MiB |

## Page processes and dispatch

| Measurement | Cove Lab 0.3.5 | Cove Lab 0.3.4 | Cove 0.4.2 | Safari 27.3 |
|---|---:|---:|---:|---:|
| Page CPU · 0–15 s | 48.90% | 47.68% | 53.63% | 77.43% |
| Page CPU · 15–25 s | 8.52% | 2.47% | 0.11% | 0.16% |
| Page CPU · 25–55 s | 1.49% | 3.90% | 0.04% | 0.11% |
| Page CPU · 55–115 s | 0.84% | 0.85% | 0.01% | 0.08% |
| Page CPU · 25–115 s | 1.056% | 1.869% | 0.016% | 0.088% |
| Page CPU · 15–115 s | 1.802% | 1.929% | 0.026% | 0.095% |
| Page CPU time · 0–115 s | 9.163 s | 9.105 s | 8.109 s | 11.769 s |
| Page CPU time · 55–115 s | 0.502 s | 0.511 s | 0.003 s | 0.046 s |
| Last local request | 2,247 ms | 2,200 ms | 3,048 ms | 2,828 ms |

## How to read these numbers

Lab 0.3.4 served as the control. Its host includes Chromium’s main process, AppKit, the embedded GPUI window, the toolbar reader and navigation. WebKit delegates other work to different processes. For example, the network process averaged about 1.05% of a core over seconds 25–115 in Cove 0.4.2. Compare total CPU as well as the individual roles. CPU averages are weighted by the actual duration of each interval. The 25–115 s interval matches the earlier benchmark. The 15–115 s interval includes the transition after loading. The 0–115 s CPU time also includes the initial load.

The Mac ran macOS 27.3 on an Apple M1 with eight logical cores and 16 GiB of RAM. On December 22, 2026 we measured Lab 0.3.4, Lab 0.3.5, Cove 0.4.2, Lab 0.3.5, Lab 0.3.4 and Safari 27.3 in sequence. The separate background pair ran just before Safari, with 0.3.4 first. Profiling and local tests ran separately. No third-party extensions were added and no tabs were put to sleep in the comparison.

All Cove builds used disposable profiles. All Lab trials used the corresponding packaged engine host with its bundled workspace extension, GPUI and the mock test Keychain. Safari used the existing session. Its WebContent process count went from 3 to 13. Processes do not map one-to-one to tabs. Existing Safari work, cache state, reused processes and changing sites affect the comparison. Subtracting the baseline only estimates added memory. It cannot isolate the CPU used by ten new tabs.

Sampling started with an 11-second period before opening the pages. Nine local URLs redirected to public sites at the start and the tenth, Hacker News, followed two seconds later. The last request time measures dispatch to the loopback server. It does not measure how quickly the public pages rendered. Only disposable Cove profiles were queried for page titles. Safari tab contents were never read.

CPU is process CPU time divided by elapsed time. One logical core equals 100%. The host is a subset of the whole browser. Counters exclude processes which exited before the next sample. The CPU times are approximate, especially during loading. WebKit processes are grouped by macOS accounting group. Chromium includes the host and descendants, including the workspace bridge.

Footprint is the sum of macOS physical footprint counters at each sample. Settled memory uses the median at 25, 35, 45 and 55 seconds. Late memory uses the median at 55 through 115 seconds in ten-second steps. The average over 15–115 seconds uses linear interpolation between ten-second samples, giving the two endpoints half weight. Summed resident memory can count shared pages multiple times. CPU windows cover elapsed time, so short bursts can raise an interval average.

See the [page list](tests/benchmark/urls.txt), [test harness](tests/benchmark/bench.py) and [verification notes](VERIFICATION.md).
