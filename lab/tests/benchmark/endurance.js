// Uses playback.html's viewport and unchanged WebGPU scene. No audio is sent to speakers.
window.endurance = (() => {
    const video = document.createElement('video');
    video.playsInline = true;
    const source = new MediaSource();
    const audio = new AudioContext({sampleRate: 48000, sinkId: {type: 'none'}});
    const analyser = audio.createAnalyser();
    analyser.fftSize = 2048;
    const samples = new Float32Array(analyser.fftSize);
    const silent = audio.createGain();
    silent.gain.value = 0;
    audio.createMediaElementSource(video).connect(analyser).connect(silent).connect(audio.destination);
    const segments = [], changes = [], pulses = [], seeks = [];
    let stream, frame, sampling, lastPulse = -Infinity, epoch = 0, waiting = 0;
    function require(ok, reason) {
        if (!ok) throw new Error(reason);
    }
    async function limit(promise, ms, label) {
        let timer;
        try {
            return await Promise.race([promise, new Promise((_, reject) => {
                timer = setTimeout(() => reject(new Error(label)), ms);
            })]);
        } finally {
            clearTimeout(timer);
        }
    }
    function event(node, name) {
        return new Promise(resolve => node.addEventListener(name, resolve, {once: true}));
    }
    async function download(path) {
        const response = await fetch(path);
        require(response.ok, 'Missing media segment');
        return response.arrayBuffer();
    }
    async function append(buffer, bytes) {
        const updated = event(buffer, 'updateend');
        buffer.appendBuffer(bytes);
        await limit(updated, 3000, 'SourceBuffer timeout');
        require(!video.error, 'Decoder error');
    }
    async function feed() {
        const image = source.addSourceBuffer('video/mp4; codecs="avc1.64001f"');
        const sound = source.addSourceBuffer('audio/mp4; codecs="mp4a.40.2"');
        // Both streams share a 16 s timeline. Switch only at keyframe boundaries.
        async function soundtrack() {
            await append(sound, await download('init-2.mp4'));
            for (let i = 1; i <= AUDIO_COUNT; ++i) {
                await append(sound, await download('seg-2-' + i + '.m4s'));
            }
        }
        async function pictures() {
            let last = -1, mbps = 0;
            for (let i = 1; i <= 8; ++i) {
                // Reserve 25% delivery headroom over the high tier's 3 Mb/s.
                const tier = mbps >= 4 ? 1 : 0;
                if (tier !== last) await append(image, await download('init-' + tier + '.mp4'));
                const begin = performance.now();
                const bytes = await download('seg-' + tier + '-' + i + '.m4s');
                mbps = bytes.byteLength * 8 / (performance.now() - begin) / 1000;
                segments.push({tier, mbps: round(mbps)});
                await append(image, bytes);
                last = tier;
            }
        }
        await Promise.all([soundtrack(), pictures()]);
        source.endOfStream();
    }
    function pictureTime(_, info) {
        frame = info;
        if (changes.at(-1)?.width !== info.width) {
            changes.push({width: info.width, time: round(info.mediaTime)});
        }
        video.requestVideoFrameCallback(pictureTime);
    }
    // Detect the leading edge of each decoded 80 ms tone. Compare it to the
    // video presentation timeline, compensating for the analyser's sample window.
    function inspect() {
        sampling = requestAnimationFrame(inspect);
        const now = performance.now();
        if (!frame || video.seeking || now - lastPulse < 300 ||
            Math.abs(now - frame.expectedDisplayTime) > 100) return;
        analyser.getFloatTimeDomainData(samples);
        const index = samples.findIndex(x => Math.abs(x) > 0.10);
        if (index < 0) return;
        lastPulse = now;
        const pulse = now - 1000 * (samples.length - index) / audio.sampleRate;
        const time = frame.mediaTime + (pulse - frame.expectedDisplayTime) / 1000;
        const marker = Math.floor(time) + 0.5;
        pulses.push({epoch, marker, video_minus_marker_ms: round((time - marker) * 1000)});
    }
    async function start() {
        stage.textContent = 'Adaptive video and audio';
        viewport.append(video);
        const open = event(source, 'sourceopen');
        video.src = URL.createObjectURL(source);
        const playing = Promise.all([audio.resume(), video.play()]);
        await open;
        stream = feed();
        video.requestVideoFrameCallback(pictureTime);
        await limit(playing, 5000, 'Playback startup timeout');
        video.onwaiting = () => {if (!video.seeking) ++waiting};
        inspect();
    }
    async function picture() {
        if (!document.pictureInPictureEnabled) return {status: 'unavailable'};
        try {
            const view = await limit(video.requestPictureInPicture(), 2500, 'PiP timeout');
            require(document.pictureInPictureElement === video && view.width > 0, 'No PiP video');
            const advanced = video.currentTime;
            await sleep(350);
            require(video.currentTime > advanced, 'PiP playback did not advance');
            await document.exitPictureInPicture();
            require(!document.pictureInPictureElement, 'PiP did not exit');
            return {status: 'entered, played and exited'};
        } catch (e) {
            if (document.pictureInPictureElement) await document.exitPictureInPicture();
            return {status: e.name, reason: e.message};
        }
    }
    async function pointer() {
        if (!video.requestPointerLock) return {status: 'unavailable'};
        const released = event(document, 'pointerlockchange').then(async () => {
            if (document.pointerLockElement !== video) return false;
            const exit = event(document, 'pointerlockchange');
            document.exitPointerLock();
            await exit;
            return !document.pointerLockElement;
        });
        try {
            await limit(video.requestPointerLock(), 2000, 'Pointer request timeout');
            require(await limit(released, 1500, 'Pointer release timeout'), 'No pointer lock');
            return {status: 'locked and released'};
        } catch (e) {
            return {status: e.name, reason: e.message};
        } finally {
            if (document.pointerLockElement) document.exitPointerLock();
        }
    }
    async function seek(target) {
        const start = performance.now();
        const settled = event(video, 'seeked');
        ++epoch;
        frame = undefined;
        video.currentTime = target;
        await limit(settled, 2000, 'Seek timeout');
        const displayed = await limit(new Promise(resolve => {
            video.requestVideoFrameCallback((_, info) => resolve(info.mediaTime));
        }), 2000, 'No frame after seeking');
        seeks.push({target, displayed: round(displayed), latency_ms: round(performance.now() - start)});
    }
    async function finish() {
        await stream;
        while (video.currentTime < 11) {
            require(!video.error && !video.paused, 'Playback interrupted');
            await sleep(50);
        }
        const adaptive = changes.slice();
        await seek(2.25);
        await sleep(1100);
        await seek(12.25);
        await limit(event(video, 'ended'), 6000, 'Stream did not end');
        cancelAnimationFrame(sampling);
        const quality = video.getVideoPlaybackQuality();
        const result = {segments, adaptive, pulses, seeks, waiting, hidden,
            duration: round(video.duration), total: quality.totalVideoFrames,
            dropped: quality.droppedVideoFrames};
        await audio.close();
        URL.revokeObjectURL(video.src);
        video.remove();
        video.removeAttribute('src');
        video.load();
        return result;
    }
    async function graphics() {
        stage.textContent = 'Sustained WebGPU';
        hidden = document.hidden;
        const abort = new AbortController();
        try {
            const scene = await render(abort.signal);
            return {...scene, hidden};
        } catch (e) {
            return {error: e.message};
        } finally {
            abort.abort();
        }
    }
    return {start, picture, pointer, finish, graphics};
})();
