// Options page: what the extension sends to the desktop app.
const DEFAULT_TYPES =
  "zip rar 7z tar gz bz2 xz iso img exe msi dmg pkg apk deb rpm appimage " +
  "mp4 mkv avi mov wmv webm flv m4v mp3 m4a flac wav ogg aac opus pdf epub torrent";

const defaults = {
  interceptDownloads: false,
  interceptTorrents: false,
  captureTypes: DEFAULT_TYPES,
  minSizeKb: 0,
  skipSites: ""
};

const $ = (id) => document.getElementById(id);

chrome.storage.local.get(defaults, (s) => {
  $("interceptDownloads").checked = s.interceptDownloads;
  $("interceptTorrents").checked = s.interceptTorrents;
  $("captureTypes").value = s.captureTypes;
  $("minSizeKb").value = s.minSizeKb;
  $("skipSites").value = s.skipSites;
});

$("save").addEventListener("click", () => {
  const types = $("captureTypes").value.toLowerCase().replace(/[.,;]/g, " ").split(/\s+/).filter(Boolean).join(" ");
  const size = Math.max(0, parseInt($("minSizeKb").value, 10) || 0);
  chrome.storage.local.set(
    {
      interceptDownloads: $("interceptDownloads").checked,
      interceptTorrents: $("interceptTorrents").checked,
      captureTypes: types,
      minSizeKb: size,
      skipSites: $("skipSites").value.trim()
    },
    () => {
      $("captureTypes").value = types;
      $("minSizeKb").value = size;
      $("saved").textContent = "Saved";
      setTimeout(() => ($("saved").textContent = ""), 1500);
    }
  );
});
