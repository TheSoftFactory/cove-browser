# Ten public pages on Apple silicon

Cove Lab used 899.8 MiB at 25–55 seconds, 195.2 MiB more than Cove 0.4.2. The difference was already 150.9 MiB before loading. The ten pages added 669.5 MiB in Lab and 625.2 MiB in 0.4.2.

Lab averaged 81.43% CPU during the first 15 seconds, compared with 85.53% for 0.4.2. Lab kept working longer. Its 25–55 second CPU was 6.15%, including 4.97 percentage points from renderers. It fell to 1.66% over the next minute, compared with 1.21% for 0.4.2.

Safari started at 1,100.0 MiB and reached 2,016.0 MiB with the extra pages. Its existing session makes direct rankings unreliable.

## Browser CPU

| Measurement | Cove Lab 0.3.2 | Cove 0.4.2 | Safari 27.3 |
|---|---:|---:|---:|
| CPU · 0–15 s | 81.43% | 85.53% | 129.17% |
| CPU · 25–55 s | 6.15% | 1.08% | 4.73% |
| CPU · 55–115 s | 1.66% | 1.21% | 3.34% |
| Median late ten-second CPU sample | 1.52% | 1.27% | 3.42% |
| Host CPU · 25–115 s | 0.70% | 0.07% | 0.73% |
| Preload CPU · 5–11 s | 4.21% | 0.30% | 0.63% |
| CPU time · first 15 s | 12.26 s | 12.89 s | 19.48 s |
| Host interrupt wakes per second | 2.71 | 3.57 | 70.22 |

## Memory

| Measurement | Cove Lab 0.3.2 | Cove 0.4.2 | Safari 27.3 |
|---|---:|---:|---:|
| Starting footprint | 230.3 MiB | 79.4 MiB | 1,100.0 MiB |
| Footprint · 25–55 s | 899.8 MiB | 704.6 MiB | 2,016.0 MiB |
| Added footprint · 25–55 s | 669.5 MiB | 625.2 MiB | 916.0 MiB |
| Footprint · 55–115 s | 886.1 MiB | 703.5 MiB | 2,012.8 MiB |
| Summed RSS · 25–55 s | 2,700.1 MiB | 1,741.8 MiB | 2,939.6 MiB |
| Page-process footprint · 25–55 s | 693.4 MiB | 606.7 MiB | 1,794.1 MiB |

## Page processes and dispatch

| Measurement | Cove Lab 0.3.2 | Cove 0.4.2 | Safari 27.3 |
|---|---:|---:|---:|
| Page CPU · 0–15 s | 44.88% | 54.60% | 83.64% |
| Page CPU · 25–55 s | 4.97% | 0.05% | 1.75% |
| Page CPU · 55–115 s | 0.92% | 0.04% | 0.86% |
| Last local request | 2,222 ms | 3,046 ms | 2,263 ms |

## How to read these numbers

The first three ten-second CPU readings after the 25-second mark were 13.61%, 2.72% and 2.12% in Lab. Lab’s median renderer footprint was 693.4 MiB and its host used 125.5 MiB. For Cove 0.4.2 the page processes used 606.7 MiB and the host used 33.3 MiB. Each figure is a separate median. The host includes the engine’s browser process, GPUI, AppKit and integration code. These counters cannot attribute CPU to a specific function or website.

The Mac had an Apple M1 with eight logical cores, 16 GiB of RAM and macOS 27.3. One sequential run per browser on December 22, 2026, in the order Cove 0.4.2, Lab 0.3.2, Safari 27.3. No test added third-party extensions or manually put tabs to sleep.

Both Cove builds used disposable profiles. Lab used the packaged engine host with its bundled workspace extension, GPUI and the mock test Keychain. Safari used the existing session. Its WebContent process count went from 13 to 23. Processes do not map one-to-one to tabs. Existing Safari work, cache state, reused processes and changing sites affect the comparison. Subtracting the baseline only estimates added memory. It cannot isolate the CPU used by ten new tabs.

Each browser warmed up for 11 seconds. Nine local URLs redirected to public sites at the start and the tenth, Hacker News, followed two seconds later. All three trials received ten distinct requests. The last request time measures dispatch to the loopback server. It does not measure how quickly the public pages rendered. Only disposable Cove profiles were queried for page titles. Safari tab contents were never read.

CPU is process CPU time divided by elapsed time. One logical core equals 100%. The host is a subset of the whole browser. Counters exclude processes which exited before the next sample. WebKit processes are grouped by macOS accounting group. Chromium includes the host and descendants, including the workspace bridge.

Footprint is the sum of macOS physical footprint counters at each sample. Settled memory uses the median at 25, 35, 45 and 55 seconds. Late memory uses the median at 55 through 115 seconds in ten-second steps. Summed resident memory can count shared pages multiple times. CPU windows cover elapsed time, so short bursts can raise an interval average.

See the [page list](tests/benchmark/urls.txt), [test harness](tests/benchmark/bench.py) and [verification notes](VERIFICATION.md).
