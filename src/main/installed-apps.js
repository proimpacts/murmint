'use strict';
const path = require('path');
const { execFile } = require('child_process');
const { app, dialog, nativeImage } = require('electron');

// not apps: uninstallers, updaters and parts of Windows
const SKIP_PROC = /^(unins\d*|uninstall.*|update|updater|installer|setup|helper|.*_proxy|mmc|control|rundll32|msiexec|explorer|cscript|wscript|regedit|taskmgr|dllhost|applicationframehost|textinputhost|shellexperiencehost|startmenuexperiencehost|searchhost|lockapp|systemsettingsbroker)$/i;
const norm = (p) => path.basename(String(p || '')).replace(/\.exe$/i, '').toLowerCase();
const byName = (a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base' });

const cache = { icons: new Map() };

async function iconOf(file) {
  if (cache.icons.has(file)) return cache.icons.get(file);
  let url = null;
  try {
    let img = /\.(ico|png)$/i.test(file) ? nativeImage.createFromPath(file) : await app.getFileIcon(file, { size: 'normal' });
    if (!img.isEmpty()) url = img.resize({ width: 32, height: 32 }).toDataURL();
  } catch { /* no icon for this one: the page shows a plain placeholder */ }
  cache.icons.set(file, url);
  return url;
}

async function withIcons(list) {
  const out = [];
  for (let i = 0; i < list.length; i += 8) {
    const chunk = list.slice(i, i + 8);
    const icons = await Promise.all(chunk.map((a) => iconOf(a.iconPath)));
    chunk.forEach((a, k) => out.push({ name: a.name, process: a.process, icon: icons[k] }));
  }
  return out;
}

function unique(list) {
  const seen = new Map();
  for (const a of list) if (!seen.has(a.process) || a.name.length < seen.get(a.process).name.length) seen.set(a.process, a);
  return [...seen.values()].sort(byName);
}

const RUNNING_SCRIPT = `
$ErrorActionPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$found = Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.Path } | ForEach-Object {
  [pscustomobject]@{ name = $(if ($_.Description) { $_.Description } else { $_.ProcessName }); exe = $_.Path }
}
ConvertTo-Json -Compress -InputObject @($found)
`;

/** Programs with a window open right now, for adding one that isn't in any list. Not cached: it changes. */
function running() {
  const self = norm(process.execPath);
  return new Promise((resolve) => {
    execFile('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', RUNNING_SCRIPT],
      { windowsHide: true, timeout: 20000, maxBuffer: 4 << 20 }, async (err, stdout) => {
        let list = [];
        try { list = err ? [] : JSON.parse(stdout || '[]'); } catch { list = []; }
        const apps = unique(list
          .filter((a) => a && /\.exe$/i.test(a.exe || '') && !SKIP_PROC.test(norm(a.exe)) && norm(a.exe) !== self && norm(a.exe) !== 'murmint')
          .map((a) => ({ name: String(a.name || norm(a.exe)).trim(), process: norm(a.exe), iconPath: a.exe })));
        resolve(await withIcons(apps));
      });
  });
}

/** For a program that has no Start Menu entry (a portable one): pick its file. */
async function pick(win) {
  const r = await dialog.showOpenDialog(win || undefined, {
    title: 'Choose a program',
    properties: ['openFile'],
    filters: [{ name: 'Programs', extensions: ['exe'] }],
  });
  if (r.canceled || !r.filePaths[0]) return null;
  const file = r.filePaths[0];
  return { name: path.basename(file).replace(/\.exe$/i, ''), process: norm(file), icon: await iconOf(file) };
}

module.exports = { pick, running };
