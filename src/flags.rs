pub const BROWSER_FLAGS: &[&str] = &[
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-background-networking",
    "--disable-sync",
    "--disable-breakpad",
    "--disable-crash-reporter",
    "--disable-domain-reliability",
    // GPUI owns address suggestions. Avoid an idle WebUI renderer for the
    // hidden address bar. Keep Chromium’s omnibox and its navigation APIs.
    "--disable-features=OptimizationHints,MediaRouter,AutofillServerCommunication,ChromeWhatsNewUI,SpareRendererForSitePerProcess,Prerender2,WebUIOmniboxPopup",
    // Let Blink decide timer eligibility. The shorter grace period targets
    // pages hidden while loading. Limit strongly retained resources only.
    // Cache fewer empty PartitionAlloc spans. The foreground keeps more
    // room for reuse than a hidden renderer. This does not cap live allocations.
    // A slightly deeper decoded queue absorbs the opening bitrate burst of
    // high-resolution video. Keep Chromium in charge of low-delay playback.
    "--enable-features=IntensiveWakeUpThrottling:grace_period_seconds/15,MemoryCacheStrongReference:memory_cache_strong_ref_total_size_threshold/4194304/memory_cache_strong_ref_resource_size_threshold/1048576,PartitionAllocAdjustSizeWhenInForeground:background-ring-size/16/foreground-ring-size/128,PartitionAllocLargeEmptySlotSpanRing:ring-size/16,JointMediaOptimizer:MediaInitialBufferingSizeForHaveEnough/6",
    // Reduce lookahead for lazy images and frames on fast or unclassified
    // connections. Preserve eager content and the slow-network defaults.
    "--blink-settings=lazyLoadingImageMarginPx4G=480,lazyLoadingImageMarginPxUnknown=960,lazyLoadingFrameMarginPx4G=800,lazyLoadingFrameMarginPxUnknown=1600",
    // Let V8 choose collector parallelism. Allow its one low-activity
    // reduction pass to start sooner, including for initially hidden pages.
    // This is an isolate setting, not a deadline or a tab suspension policy.
    // Give short-lived scripts more time before feedback allocation and
    // optimized compilation. Keep loop tiering, WebAssembly and JIT enabled.
    "--js-flags=--optimize-for-size --memory-reducer-gc-count=1 --gc-memory-reducer-start-delay-ms=15000 --invocation-count-for-maglev=1500 --invocation-count-for-turbofan=6000 --invocation-count-for-feedback-allocation=24",
];
