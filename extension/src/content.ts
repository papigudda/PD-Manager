function reportModifier(e: KeyboardEvent | MouseEvent) {
  try {
    void chrome.runtime.sendMessage({
      type: 'pd_hold_key_state',
      alt: e.altKey,
      ctrl: e.ctrlKey,
      shift: e.shiftKey,
    });
  } catch {
    // Ignore when extension context reloads
  }
}

window.addEventListener('keydown', reportModifier, { passive: true, capture: true });
window.addEventListener('keyup', reportModifier, { passive: true, capture: true });
window.addEventListener('mousedown', reportModifier, { passive: true, capture: true });
