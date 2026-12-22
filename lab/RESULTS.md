# Cove Lab 0.2.0 · Ten public pages

The final single-window build used **855.5 MiB** at 25–55 seconds. The comparable footprint was 944.8 MiB for Cove 0.4.2 and 930.3 MiB for Safari. Lab had the largest summed resident set and the highest 25–55 second CPU. One live run per final browser cannot establish a ranking.

## Ten pages kept live

| Measurement | Cove 0.4.2 | Cove Lab 0.2.0 | Safari 27.3 |
|---|---:|---:|---:|
| Footprint · 25–55 s | 944.8 MiB | 855.5 MiB | 930.3 MiB |
| CPU · 0–15 s | 131.83% | 82.53% | 122.36% |
| CPU · 25–55 s | 3.72% | 5.84% | 2.48% |
| CPU · 55–115 s | 3.07% | 1.90% | 6.64% |
| Median late 10 s CPU sample | 2.86% | 2.28% | 2.84% |
| Host CPU · 25–115 s | 0.13% | 0.26% | 0.90% |
| Starting footprint | 78.9 MiB | 188.6 MiB | 129.5 MiB |
| Additional footprint | 865.9 MiB | 666.9 MiB | 800.8 MiB |
| Footprint · 55–115 s | 1,029.8 MiB | 836.0 MiB | 930.2 MiB |
| Summed RSS · 25–55 s | 1,802.1 MiB | 2,647.2 MiB | 1,762.2 MiB |
| Page process footprint · 25–55 s | 815.2 MiB | 688.2 MiB | 771.5 MiB |
| Page CPU · 0–15 s | 86.76% | 47.04% | 79.08% |
| Page CPU · 25–55 s | 1.72% | 5.26% | 0.08% |
| Page CPU · 55–115 s | 1.11% | 1.51% | 2.03% |
| Host interrupt wakes per second | 8.40 | 2.98 | 74.28 |

Safari's six late 10-second samples ranged from 2.46% to 26.14%. Its networking process averaged 3.42% of one core during the minute. The median late sample and the whole-minute average describe different aspects of that run.

## Where Lab spent CPU

At 25–55 seconds, Chromium renderers used **5.26%** of a core, 90% of Lab CPU, and **688.2 MiB**. The host, including GPUI, used 0.30% of one core in that interval. Total CPU in the three consecutive ten-second windows fell from 13.37% to 2.54% to 1.61%. This localizes most work to the renderer group early in the interval. These counters cannot identify a particular website or script.

## Matched tuning experiment

| Measurement | Lab candidate, standard | Lab candidate, tuned |
|---|---:|---:|
| CPU · 0–15 s | 88.25% | 80.36% |
| Footprint · 25–55 s | 878.8 MiB | 867.3 MiB |
| CPU · 25–55 s | 5.96% | 5.58% |
| CPU · 55–115 s | 0.97% | 1.55% |
| Page process footprint · 25–55 s | 702.5 MiB | 696.9 MiB |
| Page CPU · 0–15 s | 50.39% | 45.62% |
| Page CPU · 25–55 s | 5.19% | 5.03% |
| Page CPU · 55–115 s | 0.63% | 1.15% |

Both runs used the same candidate binary. The tuned settings requested a smaller V8 heap policy and disabled spare renderers and speculative prerendering. At 15 seconds the tuned trial counted 20 renderer processes and the control counted 21. Physical footprint fell by 11.5 MiB and load-period renderer CPU fell by 4.77 percentage points. Late renderer CPU went up by 0.52 points. A sustained CPU improvement is unproven. The flags were tested together. Smaller heaps can increase collection work.

The final build also adds a native Space chooser and event-driven redraw handling. The live comparison uses this final build. The flag comparison above uses the earlier matched pair. The sidebar batches changes and skips identical snapshots. Site isolation and the renderer sandbox remain enabled. An earlier integration check using a different host build and the default Keychain measured 880.9 MiB. It is excluded from the matched pair.

## Explicitly unloading background pages

In a separate disposable run, 9 of 10 pages were confirmed asleep at 62.1 seconds. Physical footprint went from **873.6 MiB** with the pages live at 25–55 seconds to **230.85 MiB** at 75–115 seconds, a difference of **642.7 MiB** (73.6%). CPU averaged **0.23%** at 75–115 seconds. The remaining renderers averaged 0.019% of one core. Time since page load also affects CPU and memory.

This test copy automatically invoked the manual sleep action after warmup. The distributed build requires confirmation for each tab. Sleeping pages stop running and reload on selection. A form or in-page state can be lost. These figures are excluded from the live comparison.

## Measurement method

- Apple M1 Mac mini, 16 GiB, macOS 27.3. Each browser was running at dispatch. We opened the same [ten public URLs](tests/benchmark/urls.txt) via unique loopback redirects. Hacker News followed the first nine by two seconds. Every included run reached all ten redirect routes. This verifies dispatch, not identical page contents, time to interactive or successful sign-in.
- We used temporary profiles for both Cove builds. The final Lab trial used the packaged inner executable, bundled GPUI and worker, normal tuning flags and a temporary Chromium test Keychain. It excludes the outer launcher's start time. The ordinary application retains normal macOS Keychain behavior. No optional extension ran in the main trials. Safari used its existing session with one WebContent process at baseline. No scripted Safari page or history inspection was used. Safari caches, content, extensions, window sizes and the network were uncontrolled.
- CPU is process user and system time divided by elapsed time. 100% is one logical core. Processes exiting between endpoints can be missed. Chromium accounting covers the browser tree, including native messaging and helpers. WebKit accounting covers the host and related WebKit and Safari processes in its macOS accounting group. GPU process CPU is included. This does not measure GPU utilization.
- Footprint is the sum of macOS physical-footprint counters across those processes. The main median uses samples at 25, 35, 45 and 55 seconds. Late memory uses seven samples from 55 to 115 seconds. Summed RSS counts some shared mappings more than once. Rates and memory can change substantially on a rerun.
- Incomplete trials and trials blocked on the cookie store were excluded. A test run stalled in a system Keychain lookup before any of its ten redirects. Chromium's [test Keychain](https://github.com/chromium/chromium/blob/main/docs/mac_build_instructions.md#avoiding-system-permissions-dialogs-after-each-build) is confined to throwaway profiles. Test measurements cannot verify an installed browser's credential storage.

## Functional and privacy checks

The instrumented app showed one visible browser window, with a 284-point GPUI view and an 816-point browser view after resizing to 1100 points. A synthetic AppKit mouse click opened the actual Workspace. The local test created a Space, folder, saved link, routing rule and Easel, exercised Chromium split and unsplit, and opened a private page. That page reached the local fixture, stayed hidden from the regular extension and did not appear in normal history. A second profile did not receive the first profile's test cookie. The first retained it on restart.

A test Manifest V3 worker and content script exercised tab and storage APIs, scripting, an action popup setting and a dynamic network rule. [uBlock Origin Lite](https://github.com/uBlockOrigin/uBOL-home/releases/tag/2026.1218.1630) blocked a simulated ad mapped to loopback. The control reached the loopback image route. This does not certify every extension, store installation or automatic updates.

A clean test profile produced 23 Chromium NetLog events during startup and 75 seconds idle. The checked fields contained no HTTP(S) or WebSocket hosts and no TCP, UDP or QUIC destinations. This single observation does not cover OS services, extensions, searches, permission prompts, all networking or future builds.

The Rust dependency scan found two unmaintained dependencies, [paste](https://rustsec.org/advisories/RUSTSEC-2024-0436) and [ttf-parser](https://rustsec.org/advisories/RUSTSEC-2026-0192), against a local snapshot of 1,683 advisories. No known vulnerability was reported. Strict audit failed on the warnings. The Mac dependency tree includes ttf-parser through GPUI. The paste dependency appears in the lockfile but was absent from the resolved Apple silicon build tree. This check does not cover the browser binary. See the [guide](README.md) for feature and security limits.
