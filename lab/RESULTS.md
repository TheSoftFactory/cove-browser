# Ten live tabs on Apple silicon

One final run per build on a 16 GiB M1 Mac mini, macOS 27.3. The GPUI sidebar stayed open. No optional extensions ran in the lab during the benchmark. All three received all ten redirects.

| Measurement | Cove 0.4.2 | Chromium + GPUI | Safari 27.3 |
|---|---:|---:|---:|
| CPU · 0–15 s | 78.53% | 89.18% | 122.75% |
| CPU · 25–55 s | 2.19% | 6.32% | 2.89% |
| CPU · 55–115 s | 1.04% | 2.03% | 2.10% |
| Starting footprint | 77.9 MiB | 217.6 MiB | 207.2 MiB |
| Footprint · 25–55 s | 669.1 MiB | 916.9 MiB | 1,035.6 MiB |
| Additional footprint | 591.2 MiB | 699.3 MiB | 828.4 MiB |
| Footprint · 55–115 s | 669.1 MiB | 893.7 MiB | 1,034.6 MiB |
| Host CPU · 25–115 s | 0.37% | 0.25% | 0.65% |
| Summed RSS · 25–55 s | 1,673.3 MiB | 2,800.8 MiB | 2,035.8 MiB |

The GPUI process contributed 24.6 MiB and 0.006% of one core at 25–55 seconds. The process running Chromium controls and browser services is the host for the lab. All CPU totals include the sidebar and measured helpers. The GPUI process alone is not the CPU cost of the browser interface.

## How to interpret this run

- Each browser was running before dispatch. The [ten URLs](tests/benchmark/urls.txt) were opened through random loopback redirects. The last page, Hacker News, was requested two seconds after the first nine. Request receipt does not measure page load completion. The first 15 seconds measure CPU consumption, not speed.
- The CPU scale is 100% per logical core. Endpoint samples use user and system CPU time. Work by processes which exited between samples can be missed. The harness counts the Chromium process tree and matches Safari and Cove to their macOS accounting groups for WebKit helpers. GPU process CPU is included, GPU utilization is not measured.
- Physical footprint sums the kernel counters of the measured processes. The main memory value is the median at 25, 35, 45 and 55 seconds. Growth subtracts the pre-dispatch sample. The late median spans 55–115 seconds. Summed resident memory may count shared pages more than once.
- The two Cove builds used fresh disposable profiles. Safari used the existing session with three WebContent processes at baseline. Its caches, tabs, window size, cookies and extensions were uncontrolled. No Safari history or page titles were inspected. Content and ads can change between visits.
- An earlier lab build before the Web Store button measured 903.7 MiB and 6.51% CPU at 25–55 seconds, then 1.37% CPU at 55–115 seconds. The final build is shown in the table. This small sample cannot establish a stable performance ranking.

## Browser capabilities and limits

The control and extension tests exercised the packaged engine with clean profiles. A Manifest V3 fixture ran its content script and worker, accessed tab and storage APIs, injected a script into its local fixture page, read its action popup setting and registered a dynamic network rule. The GPUI host ran and Chromium moved beside it. The test did not click every toolbar action.

The [uBlock Origin Lite Chromium build](https://github.com/uBlockOrigin/uBOL-home/releases/tag/2026.1218.1630) was tested unpacked. A simulated ad request reached a loopback server in the control run. With uBlock enabled, Chromium reported the request blocked and the server saw no image request. The publisher ZIP had SHA-256 `2d2e82a714af645f79a7701dc145f4a0bbf75f966df007bc3830b123f62b14c7`.

A separate HTTP request to the catalog download endpoint returned a CRX3 container for that version. The sidebar URL logic was unit tested. End-to-end store installation, extension auto-update, password manager integration and Google-dependent services remain unverified.

## Privacy and maintenance

On a clean profile, the packaged engine with the sidebar and the launcher's flags produced 23 NetLog events across startup and 75 seconds of idle observation. No HTTP(S) or WebSocket hosts and no TCP, UDP or QUIC destinations appeared in the fields checked by the test. This measures one engine log and does not inspect all system traffic or guarantee zero telemetry in all use.

The Rust advisory scan found no reported vulnerabilities in the dependency lockfile. Its strict warning policy failed on [paste](https://rustsec.org/advisories/RUSTSEC-2024-0436) and [ttf-parser](https://rustsec.org/advisories/RUSTSEC-2026-0192), both unmaintained. GPUI pulls in ttf-parser on this Mac. The resolved Mac dependency tree did not include paste. The scan does not cover the upstream browser binary.
