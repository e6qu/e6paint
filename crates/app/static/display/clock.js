// At most one tick may wait on the main thread, even after a suspension.
self.onmessage = () => setTimeout(() => self.postMessage("tick"), 32);
self.postMessage("tick");
