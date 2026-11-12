import { invoke } from "@tauri-apps/api/core";
import { discordConfig } from "./discordConfig.svelte";

type Presence = { details: string; state?: string; listening?: boolean; startedAt?: number; endsAt?: number };

const launchedAt = Math.floor(Date.now() / 1000);
let sent: Presence | null = null;
let sentAt = 0;
let timer: ReturnType<typeof setTimeout> | undefined;

function clip(text: string) {
  const chars = [...text];
  return chars.length > 128 ? chars.slice(0, 127).join("") + "…" : text;
}

function near(a?: number, b?: number) {
  return a === b || (a !== undefined && b !== undefined && Math.abs(a - b) <= 2);
}

function sameShape(a: Presence, b: Presence) {
  return a.details === b.details && a.listening === b.listening && near(a.startedAt, b.startedAt) && near(a.endsAt, b.endsAt);
}

function send(presence: Presence | null) {
  sent = presence;
  sentAt = Date.now();
  invoke("discord_presence", { presence });
}

export function setPresence(next: Presence | null) {
  if (!discordConfig.richPresence) next = null;
  if (next) {
    next = {
      ...next,
      details: clip(next.details),
      startedAt: next.startedAt ?? launchedAt,
    };
  }
  clearTimeout(timer);
  if (next === sent) return;
  const shaped = sent && next && sameShape(sent, next);
  if (shaped && sent!.state === next!.state) return;
  const wait = shaped ? sentAt + 15_000 - Date.now() : 0;
  if (wait > 0) timer = setTimeout(() => send(next), wait);
  else send(next);
}
