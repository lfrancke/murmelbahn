/**
 * Whether the full-screen build mode is open. The 3D views of the page behind
 * it give their WebGL contexts back meanwhile.
 */
export const buildMode = $state({ open: false });

/**
 * Keeps the screen on while something is shown next to the table. Returns a
 * function that lets it sleep again. Does nothing where the browser cannot.
 */
export function keepAwake(): () => void {
  let lock: WakeLockSentinel | null = null;
  let done = false;
  const request = async () => {
    // The browser drops the lock whenever the page is hidden.
    if (done || document.visibilityState !== 'visible') return;
    try {
      lock = (await navigator.wakeLock?.request('screen')) ?? null;
      if (done) lock?.release();
    } catch {
      // Refused, for example at low battery.
    }
  };
  document.addEventListener('visibilitychange', request);
  request();
  return () => {
    done = true;
    document.removeEventListener('visibilitychange', request);
    lock?.release().catch(() => {});
  };
}
