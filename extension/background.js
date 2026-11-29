// Minimal starter: hands URLs to the TubeGrab desktop app via its tubegrab:// protocol.
//
//   tubegrab://open?url=<encoded>              -> show the video in the app (pick format / clip)
//   tubegrab://download?url=<encoded>&mode=audio -> queue immediately (mode: video | audio)
//   tubegrab://batch?url=<a>&url=<b>            -> open several links in Batch
//
// Chrome asks "Open TubeGrab?" the first time; tick "Always allow" to skip it next time.

function launch(action, urls, mode) {
  const q = new URLSearchParams();
  for (const u of [].concat(urls)) q.append("url", u);
  if (mode) q.set("mode", mode);
  const target = `tubegrab://${action}?${q}`;
  chrome.tabs.query({ active: true, currentWindow: true }, ([tab]) => {
    // Navigating to an external protocol doesn't leave the current page.
    if (tab?.id != null) chrome.tabs.update(tab.id, { url: target });
  });
}

chrome.runtime.onInstalled.addListener(() => {
  const contexts = ["page", "link", "video"];
  chrome.contextMenus.create({ id: "tg-open", title: "Open in TubeGrab", contexts });
  chrome.contextMenus.create({ id: "tg-video", title: "Download video now", contexts });
  chrome.contextMenus.create({ id: "tg-audio", title: "Download audio now", contexts });
});

chrome.contextMenus.onClicked.addListener((info, tab) => {
  const url = info.linkUrl || info.srcUrl || info.pageUrl || tab?.url;
  if (!url || !/^https?:/.test(url)) return;
  if (info.menuItemId === "tg-open") launch("open", url);
  if (info.menuItemId === "tg-video") launch("download", url, "video");
  if (info.menuItemId === "tg-audio") launch("download", url, "audio");
});

// Toolbar button (or Alt+Shift+D): open the current tab in the app.
chrome.action.onClicked.addListener((tab) => {
  if (tab.url && /^https?:/.test(tab.url)) launch("open", tab.url);
});
