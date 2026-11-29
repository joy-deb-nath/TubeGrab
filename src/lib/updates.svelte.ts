import { api, type Component } from "./api";
import { settings, toast, go, checkTools } from "./state.svelte";
import { activeCount } from "./queue.svelte";

const DAY = 20 * 60 * 60 * 1000;

export const updates = $state({
  components: [] as Component[],
  checking: false,
  /** True once versions were compared against the internet. */
  online: false,
  checkedAt: 0,
  running: null as string | null,
  log: [] as string[],
  logOpen: false,
  error: null as string | null,
});

/** Components that have something to do (update or install). */
export function pending(): Component[] {
  return updates.components.filter((c) => c.action && (c.updateAvailable || c.source === "missing"));
}

export async function checkUpdates(online = true, silent = false) {
  if (updates.checking || updates.running) return;
  updates.checking = true;
  updates.error = null;
  try {
    updates.components = await api.checkComponents(settings.ytdlpPath, online);
    if (online) {
      updates.online = true;
      updates.checkedAt = Date.now();
      settings.lastUpdateCheck = updates.checkedAt;
    }
    if (silent) {
      const p = pending();
      if (p.length) {
        toast(`Updates available: ${p.map((c) => c.name).join(", ")}`, "info", { label: "Review", run: () => go("settings") }, 8000);
      }
    }
  } catch (e) {
    updates.error = String(e);
    if (!silent) toast("Couldn't check for updates", "error");
  } finally {
    updates.checking = false;
  }
}

export function busyReason(): string | null {
  if (activeCount()) return "Finish or cancel active downloads first — the tools are in use.";
  return null;
}

async function runOne(c: Component): Promise<boolean> {
  if (!c.action) return true;
  updates.running = c.id;
  updates.log.push(`— ${c.actionLabel ?? "Update"} ${c.name} —`);
  try {
    const msg = await api.updateComponent(c.id, c.action, settings.ytdlpPath, (line) => {
      updates.log.push(line);
      if (updates.log.length > 600) updates.log.splice(0, updates.log.length - 600);
    });
    updates.log.push(`✓ ${c.name}: ${msg}`);
    return true;
  } catch (e) {
    updates.log.push(`✗ ${c.name}: ${e}`);
    toast(`${c.name}: ${e}`, "error", undefined, 8000);
    updates.logOpen = true;
    return false;
  }
}

export async function runUpdates(list: Component[]) {
  const reason = busyReason();
  if (reason) return toast(reason, "error");
  if (updates.running || !list.length) return;
  updates.log = [];
  updates.logOpen = true;
  let ok = 0;
  for (const c of list) if (await runOne(c)) ok++;
  updates.running = null;
  if (ok === list.length) {
    toast(list.length === 1 ? `${list[0].name} is up to date` : "Everything is up to date", "success");
    updates.logOpen = false;
  }
  await checkTools();
  await checkUpdates(true);
}

/** Daily background check, a few seconds after launch so startup stays instant. */
export function scheduleAutoCheck() {
  setTimeout(() => {
    if (settings.autoCheckUpdates && Date.now() - settings.lastUpdateCheck > DAY && !activeCount()) {
      checkUpdates(true, true);
    }
  }, 5000);
}
