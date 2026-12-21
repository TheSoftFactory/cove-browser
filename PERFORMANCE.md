# Cove 0.3.0 performance on Apple silicon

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
