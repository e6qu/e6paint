// One outstanding tick. Charge render time to this period and discard missed
// deadlines after a stall. The sender samples the current playhead on wake.
let deadline = performance.now();
self.onmessage = ({ data: period }) => {
    const now = performance.now();
    deadline = Math.max(now, deadline + period);
    setTimeout(() => self.postMessage("tick"), deadline - now);
};
self.postMessage("tick");
