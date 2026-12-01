// localStorage that never throws: it is missing or refuses writes in some
// private windows and when site data is blocked, and the admin must work
// all the same, only forgetting.

export function read(key, fallback = null) {
  try {
    const text = localStorage.getItem(key);
    return text === null ? fallback : JSON.parse(text);
  } catch {
    return fallback;
  }
}

/** Stores `value` as JSON under `key`; says whether it was stored. */
export function write(key, value) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
    return true;
  } catch {
    // Forget, then.
    return false;
  }
}
