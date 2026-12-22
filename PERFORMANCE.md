# Cove CPU investigation

**The original measurements overstated the evidence for a lasting increase.** Most of the earlier difference was outside the Rust host. The same builds changed order on the ten-tab test when compared side by side. A small difference remained during animation. We cannot assign the original spike to a single change.

## Where the original increase appeared

The prior measurement took three five-second samples per build at different times. The following medians come from the saved per-launch records. Helper CPU was computed within each launch by subtracting the host from the total.

| Workload | 0.3.0 total → 0.4.0 | Host | WebKit helpers |
| --- | ---: | ---: | ---: |
| 10 idle tabs | 1.56 → 2.70% | 0.59 → 0.77% | 0.98 → 1.93% |
| 1 animated canvas | 18.75 → 21.78% | 4.30 → 5.21% | 14.45 → 16.58% |

The extra helper CPU accounts for approximately 83% of the ten-tab difference and 70% of the animation difference, subject to rounding and separate medians. In the highest ten-tab 0.4.0 run, helpers used 4.63 points out of 5.60%. These samples included page startup activity. Neither the historical counters nor the matched trials identify individual web engine routines.

## Experiment 1 · Unmodified 0.3.0 and 0.4.0

| Workload | Build | Early CPU | Settled CPU | Settled range | Full CPU | Resident MiB | Ready ms | FPS |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 idle tabs | 0.3.0 | 3.34% | 0.331% | 0.331–0.331% | 1.22% | 544.0 | 1132.0 | — |
| 10 idle tabs | 0.4.0 | 1.96% | 0.414% | 0.331–0.497% | 0.90% | 524.5 | 1142.5 | — |
| 1 canvas | 0.3.0 | 23.93% | 24.010% | 23.811–24.299% | 23.90% | 229.8 | 530.5 | 60.0 |
| 1 canvas | 0.4.0 | 24.22% | 24.428% | 21.821–24.537% | 24.37% | 211.6 | 534.5 | 60.0 |

**Settled CPU by process group**, in percent of one logical core. Each cell is a separate median. Values may not sum to the median of the totals.

| Workload | Build | Cove host | Web content | GPU process | Network |
| --- | --- | ---: | ---: | ---: | ---: |
| 10 idle tabs | 0.3.0 | 0.083 | 0.248 | 0.000 | 0.000 |
| 10 idle tabs | 0.4.0 | 0.083 | 0.331 | 0.000 | 0.000 |
| 1 canvas | 0.3.0 | 5.703 | 6.901 | 10.888 | 0.537 |
| 1 canvas | 0.4.0 | 5.991 | 6.820 | 10.953 | 0.579 |

On ten tabs the five-second results reversed direction. Web content accounted for most of that movement, at 1.77% in 0.3.0 and 0.79% in 0.4.0. The host was about 0.79% in both. After settling, the host used 0.083% in both. The remaining total difference of 0.083 percentage points is about 10 ms of CPU time in a 12-second interval, one displayed counter increment. This is weak evidence for a sustained change.

The animation delivered 60 callbacks per second in both builds. The GPU helper accounted for around 11 points of CPU, followed by web content and the host. Settled total CPU rose 0.418 points in this matched comparison, with overlapping ranges. The small host increase merits monitoring. The previous three-point difference did not recur.

## Experiment 2 · 0.4.0 and the 0.4.1 patch

| Workload | Build | Early CPU | Settled CPU | Settled range | Full CPU | Resident MiB | Ready ms | FPS |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 idle tabs | 0.4.0 | 4.51% | 0.414% | 0.331–0.414% | 1.63% | 524.7 | 1202.0 | — |
| 10 idle tabs | 0.4.1 | 5.59% | 0.289% | 0.248–0.579% | 1.86% | 517.3 | 1206.0 | — |
| 1 canvas | 0.4.0 | 25.02% | 24.994% | 24.542–25.043% | 24.86% | 212.4 | 551.0 | 60.0 |
| 1 canvas | 0.4.1 | 24.72% | 24.096% | 23.979–24.876% | 24.34% | 211.4 | 558.5 | 60.0 |

**Settled CPU by process group**, in percent of one logical core. Each cell is a separate median. Values may not sum to the median of the totals.

| Workload | Build | Cove host | Web content | GPU process | Network |
| --- | --- | ---: | ---: | ---: | ---: |
| 10 idle tabs | 0.4.0 | 0.083 | 0.290 | 0.000 | 0.000 |
| 10 idle tabs | 0.4.1 | 0.165 | 0.165 | 0.000 | 0.000 |
| 1 canvas | 0.4.0 | 6.115 | 6.982 | 11.237 | 0.620 |
| 1 canvas | 0.4.1 | 5.912 | 6.737 | 10.912 | 0.620 |

The patch produced mixed results for ten tabs. The settled median fell by 0.125 percentage points, with overlapping ranges. The five-second median rose from 4.513% to 5.588%. Within that interval the host fell from 0.785% to 0.491%, while WebKit web content rose from 3.046% to 4.424%. The combined 17-second median increased by 0.235 points. Memory fell by about 7.5 MiB. Startup to the last ready tab differed by only 4 ms.

Compare within each experiment. Even the unchanged 0.4.0 result moves between batches. The patch changes multiple things together, so these totals cannot establish the benefit of any one change.

### Work removed

- The clock displayed minutes and requested a wakeup every second. It now schedules the next minute boundary when visible and schedules no clock timer when hidden. Timer tests verify the change. These are requested callbacks, not measured processor wakeups.
- Popup eligibility and window maintenance now run on browser messages, window lifecycle and housekeeping ticks. Ordinary pointer movements and paint events no longer request that work on their own.
- Background loads share the next normal refresh. Active tabs and the visible split pane retain immediate origin updates. Expiry skips an unnecessary workspace refresh when it removes nothing.
- The start canvas skips a repeated paint at identical dimensions and scale. A resize updates the affected window.


## Experiment 3 · CPU time since launch

To check whether the first five seconds after warm-up represented the whole cost, eight additional fresh launches opened ten idle tabs. The counters below include startup and are cumulative **CPU milliseconds** across the same 14 processes. Each column is a separate median. The final sample was taken eight seconds after every tab was ready. The amount of elapsed wall time includes launch and therefore varies slightly. Transient processes that did not survive until sampling are excluded.

| Build | CPU through ready + 3 s | CPU through ready + 8 s | Host through + 8 s | Web content through + 8 s | Wall time |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0.4.0 | 2170 ms | 2315 ms | 750 ms | 1150 ms | 9383 ms |
| 0.4.1 | 2160 ms | 2290 ms | 760 ms | 1120 ms | 9378.5 ms |

The cumulative median fell by 25 ms (1.1%). The change at the first checkpoint was -10 ms. The difference through the second checkpoint includes +10 ms in the host and -30 ms in the web content group. A five-second snapshot cannot stand in for the cost of opening all ten tabs.

~~~sh
python3 -B tools/compare_cpu.py /path/to/older/cove /path/to/newer/cove --pairs 4 --workload idle --startup
~~~

## Method and limitations for experiments 1–3

Apple M1 with eight cores, 16 GiB RAM, macOS 27.3. Each experiment alternates A/B then B/A for four pairs per workload, with a fresh profile per launch. The first two experiments cover 32 launches. The separate cumulative check adds eight more. All use the packaged executables, local HTTP, automatic updates disabled and no extensions or open sign-in popups. Each test page contains 200 static cards. The animated page also repaints 120 bars on a 640 × 200 canvas.

From readiness of the last tab, allow 3 seconds, then measure **early** CPU for 5 seconds and **settled** CPU for 12 more seconds. **Full** covers those 17 measured seconds. Each value is the median of four trial averages. Ready time includes launch, view setup, DOM readiness and local notification. FPS counts frame callbacks. It does not measure presented frames.

CPU equals elapsed process CPU time divided by wall time. 100% means one fully occupied core. GPU process CPU is CPU time charged to the graphics helper. It does not measure GPU utilization. Totals include the host and new WebKit helper processes present throughout the samples and gone after quit. A helper can be misattributed when unrelated WebKit windows open or close. Resident memory sums RSS at the final sample and may count shared pages twice. The system compositor and external graphics memory are excluded.

The machine was in normal use. Short samples, scheduling, display activity, power state, OS caches and thermal conditions can change results. The four paired trials do not establish statistical significance. Neither Windows nor Linux performance can be inferred. For longer-term regression testing repeat with longer windows, a fixed power state, and real workloads including video and active popups.

~~~sh
python3 -B tools/compare_cpu.py /path/to/older/cove /path/to/newer/cove --pairs 4
~~~

The script outputs one JSON record per launch. The first executable is A. The second is B. Compare only launches from the same batch and workload. Inspect the helper counts before drawing conclusions.

## Experiment 4 · Ten tabs at launch

**The batched launch opened all ten tabs 103 ms sooner.** The browser spent less CPU time overall. The five-second early window is still variable.

### Where the spike came from

On this M1, three new alternating pairs of the released builds gave medians of 4.323% for 0.4.0 and 4.752% for 0.4.1 between three and eight seconds after the last page reported ready. The WebContent share moved from 2.815% to 3.364%. In each 0.4.1 run, 61–66% of that window's CPU time landed in its first second. The WebContent processes used 115–142 ms of those 130–163 ms. The counters localize the work to a process group and time window. They cannot identify an internal WebKit function.

Cumulative CPU from launch through ready plus eight seconds was 2,215 ms on 0.4.0 and 2,206 ms on 0.4.1. Work around the three-second boundary can have a large effect on the reported five-second number.

### What changed

Cove used to select, lay out, redraw and save each new tab separately and sync again at the end of startup. It now applies the routing rules in sequence, starts the background loads at the page viewport size and presents the final selection once. Every requested page still loads. The start page begins hidden until the controls need it. An empty set of active scripts and Boosts skips a native URL query on page load.

| Median of six launches per build | 0.4.1 | Batched launch | Pairs lower with change |
| --- | ---: | ---: | ---: |
| All ten tabs ready | 1,194 ms | 1,091 ms | 6/6 |
| Cumulative CPU through ready + 3 s | 2,040 ms | 2,015 ms | 6/6 |
| Cumulative CPU through ready + 8 s | 2,303 ms | 2,248 ms | 5/6 |
| Cumulative CPU through ready + 20 s | 2,341 ms | 2,271 ms | 4/6 |
| Early CPU, +3 to +8 s | 5.560% | 5.355% | 2/6 |
| Settled CPU, +8 to +20 s | 0.201% | 0.214% | 2/6 |
| RSS at +20 s | 517.1 MiB | 513.8 MiB | 6/6 |

The median within-pair difference for early CPU was **+0.266 percentage points** even though the separate medians fell. With ranges of 2.55–5.93% and 3.06–5.92%, there is no reliable improvement in this narrow interval. Cumulative CPU through eight seconds fell 2.4% and wall time to readiness fell 8.6%. The two changes measure different things.

The twelve fresh launches alternated order in pairs. Each had one host, eleven WebContent processes including controls, one networking helper and one GPU helper. The local pages and hardware were the same as above. The new measurements used high-resolution process counters with sample times relative to the last ready callback. Use the optional Python dependency `psutil` (tested with 7.2.2) for tracing. The two commands below check routing and repeat the measurement.

~~~sh
python3 -B tools/batch_smoke.py /path/to/newer/cove
python3 -B tools/compare_cpu.py /path/to/older/cove /path/to/newer/cove --pairs 6 --workload idle --trace
~~~

### Ten public sites in a running browser

After starting Cove with a clean temporary workspace, we allowed five seconds, measured a six-second baseline and then dispatched nine public links. Hacker News followed after two seconds. A loopback server confirmed ten redirect requests and Cove's session recorded all ten expected page titles on every run. The sites were Apple, BBC News, the Rust repository on GitHub, MDN JavaScript, NASA, Python, Yosemite National Park, Rust, Wikipedia's Web browser article and Hacker News.

| Median of three runs | 0.4.1 | Batched launch |
| --- | ---: | ---: |
| CPU during first 15 s | 89.47% | 91.04% |
| CPU from 25–55 s | 3.85% | 4.16% |
| Summed RSS | 1,793.5 MiB | 1,765.9 MiB |
| RSS above baseline | 1,585.7 MiB | 1,572.1 MiB |

The order alternated between pairs. CPU includes the host and WebKit processes in the app's macOS resource group, with 100% representing one full core. First-window host CPU went from 7.72% to 7.65% and WebContent CPU from 53.16% to 54.74%. Each is a separate median. The RSS value for a run is the median of four samples at 25, 35, 45 and 55 seconds. Shared pages can be counted multiple times.

The third pair continued through 115 seconds. The last minute used 3.62% on the release and 3.68% on the patch. The results do not demonstrate a consistent live CPU reduction. Changing site content, timing and cache state can dominate small differences. These live measurements begin at URL dispatch in a running app and should be compared separately from the controlled startup trials.

## Experiment 5 · Background page views on macOS

On December 22, 2026 we compared the ten live sites from experiment 4 on the same M1 Mac. This time the baseline was the batched launch build (35d7c88). The host continued to use CPU after loading, with Hacker News in the foreground.

A separate 18-second sample of the host found six CVDisplayLink threads and WebKit display refresh callbacks. All ten native page views were still attached to the window, including the nine hidden tabs. A diagnostic build detached background views while keeping the same WebKit objects alive. A second sample showed zero CVDisplayLink threads. These diagnostic runs are separate from the timing results.

The patch restores the selected views before resizing and focusing them. Split view keeps both panes attached. A hidden start page also releases its canvas buffer after three seconds and redraws it when shown. No measured tabs were discarded. Background pages can be subject to WebKit scheduling limits.

| Build | Loading CPU | Host 25–55 s | Total 25–55 s | Host 55–115 s | Total 55–115 s | Host wakeups/s | Footprint MiB | RSS MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Before | 98.45% | 3.147% | 4.73% | 2.979% | 4.03% | 222.4 | 800.6 | 1,776.4 |
| Patched | 82.20% | 0.340% | 2.56% | 0.093% | 0.96% | 20.5 | 702.1 | 1,728.8 |
| Safari 27.3 | 122.53% | 2.963% | 5.02% | 3.039% | 4.43% | 70.9 | 847.8 | 2,104.8 |

After loading, median host CPU fell 89.2% relative to the baseline. The graphics helper’s median physical footprint changed from 49.1 to 20.3 MiB. Total footprint fell in two of the three pairs. Web content varied between runs. Treat the total memory result as a small sample of changing sites.

The three pairs ran in the order before/after, after/before and before/after. Safari ran once after the last pair. Nine sites opened together, followed by Hacker News two seconds later. Every request reached the local redirector. Each Cove run had a fresh workspace and ten verified titles with Hacker News active. Safari used its existing profile. Its final titles and foreground selection could not be verified because automation was unavailable.

Loading covers the first 15 seconds after dispatch. All runs measured 25–55 seconds. The third pair and Safari continued to 115 seconds. Process CPU uses user plus system time, with 100% representing a full logical core. The host is included in the total. Wakeups are the change in the host's interrupt wakeup counter per second from 25–55 seconds.

The measurement harness grouped the browser and its recognized helpers by macOS resource accounting group. Physical footprint sums the macOS footprint counter for each process. RSS sums resident sizes and can count shared pages repeatedly. Memory is the median of snapshots at 25, 35, 45 and 55 seconds. Table cells are separate medians across available runs. Short-lived processes can be missed. These measurements exclude the system compositor and do not measure GPU hardware utilization. An earlier Safari run had different starting conditions and used 2.10% total CPU at 25–55 seconds and 1.35% at 55–115 seconds. It is excluded from the table. Neither Safari result establishes a general ranking.

---

## Historical results for Cove 0.3.0

On an eight-core Apple M1 with 16 GiB of RAM and macOS 27.3, a single local page reported DOM readiness **549 ms** after starting Cove. A development build that waited for the inbox timer took 1293 ms in the same workload. Opening launch links immediately reduced the observed median by 58%. Other work on the machine and a dependency change between builds may have affected that comparison.

| Workload | WebKit helpers | Host MiB | Total MiB | Host CPU | Total CPU | Total CPU range | All pages ready |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Start page | 3 | 90.0 | 219.1 | 0.78% | 1.37% | 1.17–1.37% | — |
| 1 idle tab | 4 | 93.0 | 220.1 | 0.00% | 0.58% | 0.39–0.98% | 549 ms |
| 5 idle tabs | 8 | 95.9 | 361.8 | 0.39% | 1.56% | 1.17–2.65% | 809 ms |
| 10 idle tabs | 13 | 99.1 | 543.3 | 0.59% | 1.56% | 1.37–2.15% | 1149 ms |
| 1 canvas animation | 4 | 92.9 | 228.6 | 4.30% | 18.75% | 18.53–19.65% | 546 ms |

- The idle pages each contain 200 text cards. Across 48 navigations, browser-reported time from navigation start to the DOMContentLoaded handler was 35.5 ms at the median and 92 ms at the 95th percentile. The startup column also includes application launch, webview creation and the return request to the local server.
- The active page draws 120 colored bars on a 640 × 200 pixel canvas. Its median frame callback rate was 60.0 per second. This measures animation callbacks rather than confirmed display refreshes.
- The ZIP is 1.54 MiB. The executable is 2.78 MiB. The whole app contains 3.57 MiB of files. The operating system supplies WebKit separately.

## How to reproduce

Run the following command on a Mac with the application built in release mode. Substitute the path to the binary inside the application if needed.

~~~sh
python3 tools/benchmark.py target/Cove.app/Contents/MacOS/cove
~~~

Each scenario uses a fresh temporary profile with updates disabled. Results are medians of three launches, with a three-second settling period followed by a five-second CPU window. The CPU range shows the lowest and highest of those three averages. CPU is the change in process CPU time divided by elapsed wall time. One fully busy core is 100%. Short intervals and the resolution of macOS process counters can produce zeros.

Memory is the sum of resident set sizes at the end of the sample window. Total includes the host plus WebKit processes present at both samples, absent before launch and gone after quitting. Shared mappings can count more than once. Helpers that persist across trials, the system window server, graphics allocations and the Python test server are outside this estimate. Process attribution can be affected by unrelated WebKit windows. Close other browser activity for repeat runs.

These measurements describe lightweight local pages with a warm OS cache. Network latency, video, complex applications, background tabs, memory pressure, device temperature and long sessions can materially change the results. The numbers do not predict Windows or Linux resource use.
