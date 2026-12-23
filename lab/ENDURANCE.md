# Local media and endurance checks

Run from the Lab directory on a test Mac with the matching Apple silicon bundle. Keep the browser window in front. Use Python 3 with `psutil` and a local FFmpeg build with libx264, AAC, lavfi and the DASH muxer. The reference encoder is FFmpeg 7.1. All video and audio come from generated patterns. No downloads or accounts are needed.

```sh
export LAB_APP="/absolute/path/Cove Lab.app"
export FFMPEG="/absolute/path/ffmpeg"
python3 -B tests/benchmark/endurance_checks.py
python3 -B tests/benchmark/endurance.py lab > endurance.json
```

The default run takes about four minutes. For a short functional check, add `--gpu-seconds 5 --rounds 1 --settle 2`. For a longer observation, use `--gpu-seconds 1800 --rounds 10 --settle 60`. The settings and the sidebar version are included in each JSON result. Keep results from different durations separate.

The harness starts the packaged engine with the matching source launch flags, a mock Keychain and a new temporary profile. The temporary copy of the workspace extension gains loopback access and debugger permission. It attaches only to its own generated media tab, requests transient user activation for browser APIs, and detaches before WebGPU timing. This can display a debugging banner. No remote debugging port or system input driver is used. The server listens only on loopback with a random path. The test removes its profile, extension copy and local stream on exit.

## Reading a result

- **Tab switching.** The test adds nine hidden local documents to a loaded document. Each contains 1,200 synthetic rows. Three circuits yield 30 selections through the sidebar worker's select command. The page records its visible event and second animation callback using a shared time origin. Each return must increment a retained counter. The timings exclude hardware input, native sidebar dispatch and physical screen presentation. The first circuit includes first display of the nine background pages.
- **Memory.** Samples cover the one-tab baseline, ten tabs after switching, a single tab immediately after closing the other nine and the same tab after a 30-second wait. The worker checks the exact tab set. The report sums macOS physical footprint across the host and its observed descendants, including the native bridge. A missing counter invalidates a required sample. Process churn, caching and deferred collection affect the residual. A single residual cannot establish a leak.
- **Adaptive playback.** Media Source Extensions receives two-second H.264 fragments and an AAC track. The player first requests 360p and selects 720p when its last video download reached 4 Mb/s. The server paces segments three and four at 2 Mb/s and the others at 16 Mb/s. The test checks both the downloads and the actual decoded frame widths. Playback must show 360p, 720p, 360p and 720p in that order. It then seeks backward to 2.25 seconds and forward to 12.25 seconds. The next measured video frame must land within 200 ms of each target. The report includes waiting events, frame counts and seek latency.
- **Audio timing.** An 880 Hz pulse starts halfway through each second and lasts 80 ms. Web Audio decodes to a silent sink. The test estimates each pulse's onset from the analyser samples and compares it with the nearest expected marker on the video presentation timeline. At least six pulses must be detected before seeking and at least one after each seek. Absolute error above 180 ms fails this coarse check. An integer-second mismatch could alias to the same pulse phase. The result excludes speaker, Bluetooth and display latency.
- **Picture in Picture and pointer lock.** Read `summary.capabilities` separately even on a successful run. Each API is attempted with synthetic activation. The test checks video progress in the floating window and exit, and checks lock acquisition and release on the video element. An unavailable API, permission denial or timeout is reported separately and still needs a manual check. The fixture never answers a permission prompt.
- **WebGPU.** The test runs the existing 1920 × 1080 motion scene for 180 timed seconds by default. It retains the 4,096-object physics, compute and draw workload, two scan-line readbacks, warmup, interval statistics and final queue drain. It checks duration, visibility and the adapter's fallback flag. Sampling every 15 seconds provides a memory series. The CPU sample includes setup and teardown. Frame rate describes submissions paced by animation callbacks.

A nonzero exit status indicates a failed required check or an interrupted trial. Inspect `summary.failures` and the raw observations. The local player exercises unencrypted media only. Protected services, physical controllers, perceived sync, pointer motion and Escape behavior, floating-window placement, additional machines and all-day memory trends require separate testing.
