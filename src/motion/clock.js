// Paused, muted clips: never use browser playback as the render clock.
(() => {
  function waitFor(video, event, action) {
    return new Promise((resolve, reject) => {
      const cleanup = () => {
        clearTimeout(timer);
        video.removeEventListener(event, done);
        video.removeEventListener('error', failed);
      };
      const done = () => { cleanup(); resolve(); };
      const failed = () => { cleanup(); reject(Error('Cannot decode clip: ' + video.src)); };
      const timer = setTimeout(() => {
        cleanup(); reject(Error('Clip timed out waiting for ' + event + ': ' + video.src));
      }, 120000);  // generous: a loaded host decodes 1080p clips slowly
      video.addEventListener(event, done, {once: true});
      video.addEventListener('error', failed, {once: true});
      try { action(); } catch (error) { cleanup(); reject(error); }
    });
  }

  window.MOTION_VIDEO = {
    async load(video, clip) {
      video.autoplay = false;
      video.loop = false;
      video.muted = true;
      video.preload = 'auto';
      video.pause();
      if (video.error) throw Error('Cannot decode clip: ' + video.src);
      if (video.readyState < 2) await waitFor(video, 'loadeddata', () => video.load());
      if (!Number.isFinite(video.duration) || video.duration <= 0) {
        throw Error('Clip has no finite duration: ' + video.src);
      }
      if ((clip.in || 0) + clip.duration * (clip.rate || 1) > video.duration + 0.001) {
        throw Error('Clip trim exceeds source duration: ' + clip.src);
      }
    },
    async seek(video, seconds) {
      video.pause();
      video.muted = true;
      if (!Number.isFinite(seconds) || seconds < 0 || seconds >= video.duration) {
        throw Error('Clip seek outside source duration: ' + video.src);
      }
      if (video.seeking || Math.abs(video.currentTime - seconds) > 0.000001) {
        // `seeked` means decoded, not shown: also wait until the frame is presented,
        // or the capture can show the previous seek. A seek within the frame already
        // shown presents nothing new, so that wait is bounded.
        const presented = new Promise(resolve => {
          const timer = setTimeout(resolve, 250);
          video.requestVideoFrameCallback(() => { clearTimeout(timer); resolve(); });
        });
        await waitFor(video, 'seeked', () => { video.currentTime = seconds; });
        await presented;
      }
      if (video.error || video.readyState < 2) throw Error('Clip frame unavailable: ' + video.src);
    },
  };
})();
// Virtual time: every clock the page can read follows the frame being captured, so
// CSS, Web Animations, SVG, requestAnimationFrame libraries and seeded randomness
// all render the same picture for the same time.
(() => {
  const fps = (window.MOTION && window.MOTION.fps) || 24;
  let now = 0;  // milliseconds of video time
  let stepping = false;

  Object.defineProperty(performance, 'now', {value: () => now, configurable: true});
  const RealDate = Date;
  const epoch = RealDate.now();
  function MotionDate(...args) {
    if (!new.target) return new RealDate(epoch + now).toString();
    return Reflect.construct(RealDate, args.length ? args : [epoch + now], new.target);
  }
  MotionDate.prototype = RealDate.prototype;
  MotionDate.now = () => epoch + now;
  MotionDate.parse = RealDate.parse;
  MotionDate.UTC = RealDate.UTC;
  window.Date = MotionDate;

  let seed = 0x2545f491;
  Math.random = () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), seed | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };

  const report = error => (window.reportError ? window.reportError(error) : setTimeout(() => { throw error; }));
  const realFrame = window.requestAnimationFrame.bind(window);
  let callbacks = new Map();
  let nextId = 1;
  window.requestAnimationFrame = callback => { callbacks.set(nextId, callback); return nextId++; };
  window.cancelAnimationFrame = id => { callbacks.delete(id); };
  function flush() {
    const due = callbacks;
    callbacks = new Map();
    for (const callback of due.values()) {
      try { callback(now); } catch (error) { report(error); }
    }
  }
  // While the page loads, frames still arrive (at time 0) so setup code that waits
  // for a frame does not hang. Capture takes over the frame loop.
  const pump = () => { if (!stepping) { flush(); realFrame(pump); } };
  realFrame(pump);

  // An animation is seeked to the time since it started (page load, or the frame its
  // element or class appeared) unless the scene has paused or seeked it itself.
  const managed = new WeakMap();
  function seekAnimations() {
    for (const animation of document.getAnimations()) {
      let state = managed.get(animation);
      if (!state) {
        if (animation.playState === 'paused') continue;
        state = {start: now, set: null};
        managed.set(animation, state);
      }
      if (state.owned) continue;
      if (state.set !== null && Math.abs(animation.currentTime - state.set) > 0.5) {
        state.owned = true;
        continue;
      }
      animation.pause();
      animation.currentTime = Math.max(0, now - state.start);
      state.set = animation.currentTime;
    }
    for (const svg of document.querySelectorAll('svg')) {
      if (svg.ownerSVGElement) continue;
      svg.pauseAnimations();
      svg.setCurrentTime(now / 1000);
    }
  }

  async function step(seconds) {
    stepping = true;
    now = seconds * 1000;
    flush();
    if (typeof window.renderFrame === 'function') await window.renderFrame(seconds);
    seekAnimations();
  }

  window.MOTION_CLOCK = {
    fps,
    // One captured frame. Frames are captured in order, one step each.
    frame: step,
    // Play every frame from the start up to `seconds` without capturing, so a poster
    // of a stateful animation matches the same moment in the video.
    async advanceTo(seconds) {
      for (let index = 0; index / fps < seconds - 1e-9; index++) await step(index / fps);
      await step(seconds);
    },
  };

  // Timing anchors from the measured timeline. A typo throws, so the render fails
  // instead of quietly showing a reveal at the wrong moment.
  const timeline = (window.MOTION && window.MOTION.timeline) || {scenes: []};
  const find = (list, id, kind) => {
    const found = list.find(item => item.id === id);
    if (!found) throw Error(`unknown ${kind} ${id}`);
    return found;
  };
  window.MOTION_TIME = {
    scene: id => find(timeline.scenes, id, 'scene'),
    line: id => find(timeline.scenes.flatMap(scene => scene.lines || []), id, 'line'),
    // The moment a phrase is spoken: measured when the timeline carries `heard` (seconds from
    // the line's start for each character of its text), else its character share of the line.
    phrase(id, phrase) {
      const line = window.MOTION_TIME.line(id);
      const at = line.text.indexOf(phrase);
      if (at < 0) throw Error(`phrase "${phrase}" is not in line ${id}`);
      if (line.heard) return line.start + line.heard[at];
      return line.start + (at / line.text.length) * (line.end - line.start);
    },
  };
})();
