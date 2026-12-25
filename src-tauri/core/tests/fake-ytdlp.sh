#!/bin/bash
# A fake yt-dlp and ffmpeg for the tests. What it does depends on the link.
[[ "$1" == --version || "$1" == -version ]] && echo "2026.01.02" && exit 0

work="" url="" json="" told="" proxy="" item=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    -J) json=1 ;;
    --proxy) proxy="$2"; shift ;;
    --config-locations) told="$(cat)"; shift ;;
    --playlist-items) item="$2"; shift ;;
    -P) work="$2"; shift ;;
    --) url="$2"; shift ;;
  esac
  shift
done

nothing() { echo "{\"id\":\"1\",\"title\":\"a\",\"formats\":[]}"; exit 0; }
fail() { echo "ERROR: $1" >&2; exit 1; }

[[ "$url" == */locked && "$told" != *"open sesame"* ]] && fail "[fake] 1: This video is protected by a password, use the --video-password option"
[[ "$url" == */club && "$told" != "--username 'ana'"*"--password 'it'\"'\"'s mine'"* ]] && fail "[fake] 1: This video is only available for registered users"
[[ "$url" == */abroad && -z "$proxy" ]] && fail "[fake] 1: The uploader has not made this video available in your country"
# The video stops being available when the file named after the question mark exists.
[[ "$url" == */gone-when\?* && -f "${url#*\?}" ]] && fail "[fake] 1: Video unavailable"

if [[ -n "$json" ]]; then
  case "$url" in
    */file\?*) cat "${url#*\?}"; exit 0 ;;
    */list)
      entry() { echo "{\"_type\":\"url\",\"url\":\"https://fake.test/$1\",\"id\":\"$1\",\"title\":\"$1\",\"duration\":10}"; }
      echo "{\"_type\":\"playlist\",\"title\":\"Films\",\"webpage_url\":\"$url\",\"extractor_key\":\"Fake\",\"entries\":[$(entry one),$(entry two),$(entry three)]}"
      exit 0 ;;
    # A page with two videos that share its address.
    */page)
      video() { echo "{\"id\":\"$1\",\"title\":\"video $1\",\"webpage_url\":\"$url\",\"formats\":[{\"format_id\":\"0\",\"ext\":\"mp4\",\"vcodec\":\"avc1\",\"acodec\":\"mp4a\",\"height\":720}]}"; }
      [[ -n "$item" ]] && videos="$(video "$item")" || videos="$(video 1),$(video 2)"
      echo "{\"_type\":\"playlist\",\"title\":\"Page\",\"webpage_url\":\"$url\",\"entries\":[$videos]}"
      exit 0 ;;
    */song)
      sleep 0.6
      echo "{\"id\":\"1\",\"title\":\"song\",\"webpage_url\":\"$url\",\"duration\":10,\"formats\":[{\"format_id\":\"0\",\"ext\":\"m4a\",\"vcodec\":\"none\",\"acodec\":\"mp4a\",\"filesize\":1000}]}"
      exit 0 ;;
    # It creates the file named after the question mark the first time, to answer normally the second.
    */empty-once\?*) [[ -f "${url#*\?}" ]] || { touch "${url#*\?}"; nothing; } ;;
    */empty-bot) echo "WARNING: [fake] 1: Sign in to confirm you’re not a bot" >&2; nothing ;;
    */empty) nothing ;;
  esac
  echo "{\"id\":\"1\",\"title\":\"${url##*/}\",\"webpage_url\":\"$url\",\"duration\":10,\"formats\":[{\"format_id\":\"0\",\"ext\":\"mp4\",\"vcodec\":\"avc1\",\"acodec\":\"mp4a\",\"width\":1280,\"height\":720,\"filesize\":1000}]}"
  exit 0
fi

say() { echo "@progress avc1|$1|$2|1000|NA|500"; }

# "once" fails the first time and works the second.
once() { [[ -f "$work/../../$(basename "$work").seen" ]] || { touch "$work/../../$(basename "$work").seen"; fail "$1"; }; }

case "$url" in
  */blocked) once "unable to download video data: HTTP Error 403: Forbidden" ;;
  */slow-down) once "unable to download video data: HTTP Error 429: Too Many Requests" ;;
  */offline) once "Unable to download webpage: <urlopen error [Errno 8] nodename nor servname provided>" ;;
  */offline-all-day) fail "Unable to download webpage: <urlopen error [Errno 8] nodename nor servname provided>" ;;
  */private) fail "[fake] 1: Private video. Sign in if you've been granted access to this video" ;;
esac

if [[ -f "$work/whole.mp4.part" ]]; then
  printf ' resumed' >> "$work/whole.mp4.part"
else
  printf 'video' > "$work/whole.mp4.part"
fi
say downloading 400
# A long download starts a child process, which has to stop with it.
if [[ "$url" == */long && ! -f "$work/go" ]]; then
  # The test stops it as soon as `child` exists, so that file is written last.
  touch "$work/go"
  sleep 60 &
  echo $! > "$work/child"
  wait
fi
sleep 0.4
say downloading 800
mv "$work/whole.mp4.part" "$work/whole.mp4"
echo '1' > "$work/whole.en.srt"
say finished 1000
rm -f "$work/go" "$work/child"
