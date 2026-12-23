# Ten public pages on Apple silicon

Cove Lab 0.3.3 cut host CPU from 0.756% to 0.383% of one core over 25–115 seconds. The gap with Cove 0.4.2 narrowed from 10.2× to 5.2×. Renderer CPU fell 28.9% and whole-browser CPU fell 31.2% compared with Lab 0.3.2.

Starting footprint fell 17.6 MiB as the number of startup renderers went from four to three. The ten pages took the browser to 912.8 MiB, up 8.2 MiB in this run. CPU over the first 15 seconds rose from 82.81% to 84.50%.

Safari started at 250.2 MiB with 3 web-content processes. Both Cove Lab runs used fresh profiles. All four runs received the ten requests. Lab used less total CPU and physical memory than Safari in this run, although its page processes used more CPU. Cove 0.4.2 used the least of both across the whole browser.

## Where the extra work went

**Host.** The event-loop observer could walk Chromium’s entire toolbar and enumerate native tabs up to five times a second even when GPUI had no changes. In an instrumented 20-second interval, the old host did 42 scans costing 100.6 ms of main-thread CPU. The revised host did six costing 13.4 ms. That saves about 0.44 percentage points of one core in this diagnostic. The comparison includes other changes and does not isolate every source of host CPU.

A regular window now uses workspace updates and a weak address-field reference to detect changes. Full scans still occur after changes and periodically, every three seconds in the active window or six in the background when the run loop is awake. Private and unbound windows continue refreshing locally. The browser resolves a fresh target before acting on a button. A pin change can take a few seconds to appear.

**Baseline memory.** GPUI already presents address suggestions. Disabling Chromium’s WebUI omnibox popup removed one startup renderer. A blank replacement for the underlying new-tab document and disabling other UI preloads did not show comparable savings, so neither change shipped.

**Renderer CPU.** V8 logs in disposable runs showed repeated heap compactions at about 30–33 seconds of renderer age. For several heaps, the second pass reclaimed only a few tenths of a MiB. Lab now limits the scheduled reducer to one collection per cycle. Ordinary collections continue. See the [V8 flag definitions](https://chromium.googlesource.com/v8/v8/+/master/src/flags/flag-definitions.h) for the count and start delay. Retaining more heap between collections is possible.

The diagnostic 25–35 second renderer interval fell from 13.51% to 7.66% of a core. The instrumented runs also differed in new-tab configuration and the omnibox setting. Use these timings to locate work. In the uninstrumented trials, renderer CPU fell from 5.148% to 3.214% over 25–55 seconds and from 1.222% to 1.091% over 55–115 seconds. Most of the improvement came early. No extra background timer throttling, tab discarding or process cap was used.

**Ten-page memory.** Median renderer footprint fell from 697.5 to 692.1 MiB. The helper group rose from 78.0 to 89.7 MiB and the host rose from 126.7 to 128.7 MiB. The helper group combines several services, and a single run cannot identify a cause. Medians of individual groups need not add to the median total.

**Remaining gap.** The revised Lab spent about three quarters of its post-load CPU in renderers. The 0.4.2 WebKit build [detaches background page views](https://github.com/TheSoftFactory/cove-browser/blob/v0.4.2/PERFORMANCE.md#experiment-5--background-page-views-on-macos). WebKit page processes averaged 0.013% of a core in that run. Most of the 0.4.2 CPU time went to WebKit networking. Comparing just the host overlooks both differences.

## Browser CPU

| Measurement | Cove Lab 0.3.3 | Cove Lab 0.3.2 | Cove 0.4.2 | Safari 27.3 |
|---|---:|---:|---:|---:|
| CPU · 0–15 s | 84.50% | 82.81% | 78.98% | 136.95% |
| CPU · 25–55 s | 3.92% | 6.38% | 1.11% | 4.65% |
| CPU · 55–115 s | 1.64% | 2.03% | 1.06% | 3.85% |
| Browser CPU · 25–115 s | 2.395% | 3.482% | 1.075% | 4.120% |
| Median late ten-second CPU sample | 1.27% | 2.14% | 1.16% | 3.77% |
| Host CPU · 25–115 s | 0.383% | 0.756% | 0.074% | 0.920% |
| Preload CPU · 5–11 s | 2.98% | 3.83% | 0.62% | 0.00% |
| CPU time · first 15 s | 12.71 s | 12.47 s | 11.91 s | 20.65 s |
| Host interrupt wakes per second | 2.88 | 2.62 | 3.82 | 71.37 |

## Memory

| Measurement | Cove Lab 0.3.3 | Cove Lab 0.3.2 | Cove 0.4.2 | Safari 27.3 |
|---|---:|---:|---:|---:|
| Starting footprint | 210.0 MiB | 227.6 MiB | 116.1 MiB | 250.2 MiB |
| Footprint · 25–55 s | 912.8 MiB | 904.6 MiB | 691.3 MiB | 1,210.8 MiB |
| Added footprint · 25–55 s | 702.8 MiB | 677.0 MiB | 575.1 MiB | 960.6 MiB |
| Footprint · 55–115 s | 896.2 MiB | 888.6 MiB | 690.0 MiB | 1,208.4 MiB |
| Host footprint · 25–55 s | 128.7 MiB | 126.7 MiB | 38.0 MiB | 88.8 MiB |
| Page-process footprint · 25–55 s | 692.1 MiB | 697.5 MiB | 593.7 MiB | 1,046.6 MiB |
| Summed RSS · 25–55 s | 2,623.8 MiB | 2,690.2 MiB | 1,723.2 MiB | 2,304.4 MiB |

## Page processes and dispatch

| Measurement | Cove Lab 0.3.3 | Cove Lab 0.3.2 | Cove 0.4.2 | Safari 27.3 |
|---|---:|---:|---:|---:|
| Page CPU · 0–15 s | 46.39% | 45.82% | 50.17% | 93.66% |
| Page CPU · 25–55 s | 3.21% | 5.15% | 0.02% | 1.36% |
| Page CPU · 55–115 s | 1.09% | 1.22% | 0.01% | 0.79% |
| Page CPU · 25–115 s | 1.799% | 2.531% | 0.013% | 0.979% |
| Page CPU time · 55–115 s | 0.655 s | 0.733 s | 0.005 s | 0.472 s |
| Last local request | 2,238 ms | 2,251 ms | 2,920 ms | 2,374 ms |

## How to read these numbers

The launch comparison used stock 0.3.2 as the control before profiling. Its host includes Chromium’s main process, AppKit, the embedded GPUI window, the toolbar reader and navigation. WebKit delegates other work to different processes. Compare total CPU as well as the individual roles. The 25–115 s averages combine the two post-load intervals by duration.

The Mac had an Apple M1 with eight logical cores, 16 GiB of RAM and macOS 27.3. One sequential run per browser on December 22, 2026, in the order Lab 0.3.2, Lab 0.3.3, Cove 0.4.2, Safari 27.3. Separate diagnostic runs took place between the two Lab trials. No test added third-party extensions or manually put tabs to sleep.

All Cove builds used disposable profiles. Both Lab trials used the corresponding packaged engine host with its bundled workspace extension, GPUI and the mock test Keychain. Safari used the existing session. Its WebContent process count went from 3 to 13. Processes do not map one-to-one to tabs. Existing Safari work, cache state, reused processes and changing sites affect the comparison. Subtracting the baseline only estimates added memory. It cannot isolate the CPU used by ten new tabs.

Sampling started with an 11-second period before opening the pages. Nine local URLs redirected to public sites at the start and the tenth, Hacker News, followed two seconds later. The last request time measures dispatch to the loopback server. It does not measure how quickly the public pages rendered. Only disposable Cove profiles were queried for page titles. Safari tab contents were never read.

CPU is process CPU time divided by elapsed time. One logical core equals 100%. The host is a subset of the whole browser. Counters exclude processes which exited before the next sample. WebKit processes are grouped by macOS accounting group. Chromium includes the host and descendants, including the workspace bridge.

Footprint is the sum of macOS physical footprint counters at each sample. Settled memory uses the median at 25, 35, 45 and 55 seconds. Late memory uses the median at 55 through 115 seconds in ten-second steps. Summed resident memory can count shared pages multiple times. CPU windows cover elapsed time, so short bursts can raise an interval average.

See the [page list](tests/benchmark/urls.txt), [test harness](tests/benchmark/bench.py) and [verification notes](VERIFICATION.md).
