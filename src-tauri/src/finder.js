// Runs in every frame of a page that yt-dlp can't read, and reports the videos it loads.
// It can't call the app. It opens an address that doesn't exist, and `finder.rs` reads that address and cancels it.
(() => {
  const MEDIA = /\.(m3u8|mpd|mp4|m4v|webm|mov|mp3|m4a)$/i;
  // Players from other sites that yt-dlp can read.
  const PLAYERS = /^https:\/\/(www\.)?(youtube(-nocookie)?\.com\/embed\/|player\.vimeo\.com\/video\/|(geo\.)?dailymotion\.com\/(embed|player)|streamable\.com\/|player\.twitch\.tv\/|fast\.wistia\.(net|com)\/embed\/|players\.brightcove\.net\/)/;
  const seen = new Set();
  const waiting = [];

  function look(address) {
    let url;
    try {
      url = new URL(address, location.href);
    } catch {
      return;
    }
    const place = url.origin + url.pathname;
    if (!/^https?:$/.test(url.protocol) || seen.has(place) || !(MEDIA.test(url.pathname) || PLAYERS.test(url.href))) return;
    seen.add(place);
    waiting.push(url.href);
  }

  new PerformanceObserver((list) => list.getEntries().forEach((entry) => look(entry.name))).observe({ type: "resource", buffered: true });

  // One at a time, because a second address would cancel the first before the app reads it.
  setInterval(() => {
    document.querySelectorAll("video, audio, source, iframe").forEach((one) => look(one.currentSrc || one.src));
    const url = waiting.shift();
    if (url) location.href = `offstream-found://video?${new URLSearchParams({ url, page: location.href, title: document.title })}`;
  }, 400);
})();
