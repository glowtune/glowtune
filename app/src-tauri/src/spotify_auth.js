// Spotify lyrics, step 1 (runs before the page): remember the sign-in
// headers the web player sends with its own requests, so the lyrics script
// (spotify_lyrics.js) can ask Spotify for the playing song's lyrics the same
// way the player's lyrics view does. The headers stay inside this page:
// Glowtune never reads them, only the lyrics lines come back.
//
//   page fetch / XHR to *.spotify.com ──► authorization + client-token kept (newest wins)
(() => {
  if (location.hostname !== 'open.spotify.com' || window.__glowtuneSpotifyAuth) return;
  const auth = { authorization: '', clientToken: '' };
  Object.defineProperty(window, '__glowtuneSpotifyAuth', { value: auth });

  const spotify = (url) => {
    try {
      return new URL(String(url), location.href).hostname.endsWith('spotify.com');
    } catch {
      return false;
    }
  };
  const take = (name, value) => {
    if (typeof value !== 'string' || !value) return;
    const n = String(name).toLowerCase();
    if (n === 'authorization' && value.startsWith('Bearer ')) auth.authorization = value;
    else if (n === 'client-token') auth.clientToken = value;
  };
  // Headers come as a Headers object, a plain object or [name, value] pairs.
  const takeAll = (headers) => {
    if (!headers) return;
    if (typeof headers.forEach === 'function' && !Array.isArray(headers)) {
      headers.forEach((v, k) => take(k, v));
    } else if (Array.isArray(headers)) {
      for (const [k, v] of headers) take(k, v);
    } else if (typeof headers === 'object') {
      for (const k of Object.keys(headers)) take(k, headers[k]);
    }
  };

  const fetch0 = window.fetch;
  window.fetch = function (input, init) {
    try {
      const url = input instanceof Request ? input.url : input;
      if (spotify(url)) {
        if (input instanceof Request) takeAll(input.headers);
        takeAll(init?.headers);
      }
    } catch {}
    return fetch0.apply(this, arguments);
  };

  const open0 = XMLHttpRequest.prototype.open;
  const set0 = XMLHttpRequest.prototype.setRequestHeader;
  XMLHttpRequest.prototype.open = function (method, url) {
    this.__glowtuneSpotify = spotify(url);
    return open0.apply(this, arguments);
  };
  XMLHttpRequest.prototype.setRequestHeader = function (name, value) {
    if (this.__glowtuneSpotify) {
      try {
        take(name, value);
      } catch {}
    }
    return set0.apply(this, arguments);
  };
})();
