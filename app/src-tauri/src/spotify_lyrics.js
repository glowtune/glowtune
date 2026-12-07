// Spotify lyrics, step 2: the playing song's lyrics from Spotify itself
// (what its own lyrics view shows), asked with the sign-in headers that
// spotify_auth.js kept. Only for the song Glowtune asked about: its title is
// set by Rust just before this script runs (window.__glowtuneWant).
//
//   playing title (media info) = the song asked about?
//     └─► its track: a link to it on the page (the Now playing panel), or
//         else the album in the player bar ─► Spotify's album info ─► the
//         track with that name
//           └─► Spotify's lyrics for that track ─► [[ms, words], ...]
//
// ExecuteScript can't wait for promises: the first call starts the work and
// returns {pending: true}; later calls return the stored result.
//   {pending: false, lines: [[ms, words], ...] | null, why}
(() => {
  const want = window.__glowtuneWant || '';
  const plain = (s) => (s || '').toLowerCase().replace(/\(.*?\)|\[.*?\]/g, '').replace(/[^\p{L}\p{N}]+/gu, '');
  // The page's own media info names the playing song (the player bar's
  // markup changes: "now-playing-widget" became "now-playing-widget-v2").
  const title = navigator.mediaSession?.metadata?.title || '';
  if (!title) return { pending: false, lines: null, why: 'no player' };
  if (plain(title) !== plain(want)) return { pending: false, lines: null, why: 'other song' };
  const saved = window.__glowtuneSpotifyLyrics;
  if (saved && saved.title === title) return saved.done ? { pending: false, lines: saved.lines, why: saved.why } : { pending: true };
  const auth = window.__glowtuneSpotifyAuth;
  if (!auth?.authorization) return { pending: false, lines: null, why: 'not signed in yet' };
  const bar = document.querySelector('[data-testid="now-playing-bar"]') || document.querySelector('[data-testid^="now-playing-widget"]');
  const album = bar?.querySelector('a[href^="/album/"]')?.getAttribute('href')?.match(/\/album\/([A-Za-z0-9]{22})/)?.[1];
  // A link to the track whose text is the playing title (the Now playing panel).
  let linked = null;
  for (const a of document.querySelectorAll('aside a[href^="/track/"]')) {
    const m = a.getAttribute('href').match(/^\/track\/([A-Za-z0-9]{22})/);
    if (m && plain(a.textContent) === plain(title)) {
      linked = m[1];
      break;
    }
  }
  if (!linked && !album) return { pending: false, lines: null, why: 'no track id' };

  const state = (window.__glowtuneSpotifyLyrics = { title, done: false, lines: null, why: '' });
  const headers = { authorization: auth.authorization, 'app-platform': 'WebPlayer', accept: 'application/json' };
  if (auth.clientToken) headers['client-token'] = auth.clientToken;
  const B62 = '0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ';
  const toHex = (id) => {
    let n = 0n;
    for (const c of id) n = n * 62n + BigInt(B62.indexOf(c));
    return n.toString(16).padStart(32, '0');
  };
  const toId = (hex) => {
    let n = BigInt('0x' + hex);
    let s = '';
    while (n > 0n) {
      s = B62[Number(n % 62n)] + s;
      n /= 62n;
    }
    return s.padStart(22, '0');
  };
  const meta = async (kind, id) => {
    const r = await fetch(`https://spclient.wg.spotify.com/metadata/4/${kind}/${toHex(id)}?market=from_token`, { headers });
    if (!r.ok) throw new Error(kind + ' status ' + r.status);
    return r.json();
  };
  // The album's track with the playing title (a single: its only track).
  const fromAlbum = async () => {
    const tracks = ((await meta('album', album)).disc || []).flatMap((d) => d.track || []).map((t) => toId(t.gid));
    if (tracks.length === 1) return tracks[0];
    for (const id of tracks.slice(0, 40)) {
      if (plain((await meta('track', id)).name) === plain(title)) return id;
    }
    return null;
  };
  (async () => {
    const id = linked || (await fromAlbum());
    if (!id) return (state.why = 'no track id');
    const r = await fetch(`https://spclient.wg.spotify.com/color-lyrics/v2/track/${id}?format=json&vocalRemoval=false&market=from_token`, { headers });
    if (r.status === 404) return (state.why = 'none');
    if (!r.ok) return (state.why = 'status ' + r.status);
    const lyrics = (await r.json())?.lyrics;
    if (lyrics?.syncType !== 'LINE_SYNCED') return (state.why = 'unsynced');
    state.lines = (lyrics.lines || []).map((l) => [Number(l.startTimeMs) || 0, String(l.words ?? '')]);
    state.why = 'ok';
  })()
    .catch((e) => (state.why = 'error ' + (e?.message || e)))
    .finally(() => (state.done = true));
  return { pending: true };
})();
