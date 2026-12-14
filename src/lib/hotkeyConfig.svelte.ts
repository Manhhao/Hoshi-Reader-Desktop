import { persisted } from "./persisted.svelte";
import { isMac } from "./platform";

export type ClickLookup = "off" | "left" | "right" | "middle" | "back" | "forward";

export type HotkeyConfig = {
  scanModifier: string;
  scanDelay: number;
  clickLookup: ClickLookup;
  hidePopupOnCursorExit: boolean;
  hidePopupOnCursorExitDelay: number;
  disableReaderWheel: boolean;
  sasayakiPreviousCue: string;
  sasayakiNextCue: string;
  sasayakiRepeatCue: string;
  sasayakiPlayback: string;
  toggleTracking: string;
  manualBookmark: string;
  exitReader: string;
  entryScrollModifier: string;
  previousEntry: string;
  nextEntry: string;
  mineEntry1: string;
  mineEntry2: string;
  mineEntry3: string;
  playEntryAudio: string;
  previousPage: string;
  nextPage: string;
  reversePageVertical: boolean;
  pageClickZone: number;
};

const defaults: HotkeyConfig = {
  scanModifier: "Shift",
  scanDelay: 20,
  clickLookup: "off",
  hidePopupOnCursorExit: false,
  hidePopupOnCursorExitDelay: 0,
  disableReaderWheel: false,
  sasayakiPreviousCue: "[",
  sasayakiNextCue: "]",
  sasayakiRepeatCue: "'",
  sasayakiPlayback: " ",
  toggleTracking: "p",
  manualBookmark: "t",
  exitReader: "",
  entryScrollModifier: "Alt",
  previousEntry: "Alt+ArrowUp",
  nextEntry: "Alt+ArrowDown",
  mineEntry1: "",
  mineEntry2: "",
  mineEntry3: "",
  playEntryAudio: "",
  previousPage: "ArrowLeft",
  nextPage: "ArrowRight",
  reversePageVertical: true,
  pageClickZone: 0,
};

export const readerHotkeys = [
  { key: "sasayakiPreviousCue", label: "Previous Cue", section: "Sasayaki" },
  { key: "sasayakiNextCue", label: "Next Cue", section: "Sasayaki" },
  { key: "sasayakiRepeatCue", label: "Repeat Cue", section: "Sasayaki" },
  { key: "sasayakiPlayback", label: "Play / Pause", section: "Sasayaki" },
  { key: "exitReader", label: "Exit Reader", section: "Reader" },
  { key: "toggleTracking", label: "Pause / Resume Statistics", section: "Reader" },
  { key: "manualBookmark", label: "Manual Bookmark", section: "Reader" },
  { key: "previousPage", label: "Previous Page", section: "Reader" },
  { key: "nextPage", label: "Next Page", section: "Reader" },
  { key: "previousEntry", label: "Previous Entry", section: "Popup" },
  { key: "nextEntry", label: "Next Entry", section: "Popup" },
  { key: "mineEntry1", label: "Mine Format 1", section: "Popup" },
  { key: "mineEntry2", label: "Mine Format 2", section: "Popup" },
  { key: "mineEntry3", label: "Mine Format 3", section: "Popup" },
  { key: "playEntryAudio", label: "Play Audio", section: "Popup" },
] as const;

const store = persisted<HotkeyConfig>("hotkeys.config", defaults);

export const hotkeyConfig = store.config;
const legacyClickLookup: unknown = hotkeyConfig.clickLookup;
if (typeof legacyClickLookup === "boolean") hotkeyConfig.clickLookup = legacyClickLookup ? "left" : "off";
export const saveHotkeyConfig = store.save;

export const mouseButtonTokens: Record<number, string> = {
  1: "Mouse:Middle",
  2: "Mouse:Right",
  3: "Mouse:Back",
  4: "Mouse:Forward",
};

export const clickLookupTokens: Partial<Record<ClickLookup, string>> = {
  middle: "Mouse:Middle",
  right: "Mouse:Right",
  back: "Mouse:Back",
  forward: "Mouse:Forward",
};

const mouseButtonLabels: Record<string, string> = {
  "Mouse:Middle": "Middle Click",
  "Mouse:Right": "Right Click",
  "Mouse:Back": "Back Button",
  "Mouse:Forward": "Forward Button",
};

export function isMouseHotkey(key: string): boolean {
  return key.startsWith("Mouse:");
}

export function normalizeHotkey(key: string): string {
  return key.length === 1 ? key.toLowerCase() : key;
}

export function keyboardHotkey(e: KeyboardEvent, bindings?: readonly string[]): string {
  const key = normalizeHotkey(e.key);
  const chord = (e.ctrlKey ? "Control+" : "") + (e.altKey ? "Alt+" : "") + (e.metaKey ? "Meta+" : "") + (e.shiftKey ? "Shift+" : "") + key;
  return bindings && !e.ctrlKey && !e.altKey && !e.metaKey && !bindings.includes(chord) ? key : chord;
}

export function hotkeyLabel(key: string): string {
  if (key.length > 1 && key.includes("+")) {
    const split = key.indexOf("+");
    return hotkeyLabel(key.slice(0, split)) + " + " + hotkeyLabel(key.slice(split + 1));
  }
  if (key === "Alt" && isMac) return "Option";
  if (key === "Meta") return isMac ? "Command" : "Windows";
  if (key === "ArrowUp") return "↑";
  if (key === "ArrowDown") return "↓";
  if (key === "") return "None";
  if (key === "Control") return "Ctrl";
  if (key === " ") return "Space";
  if (key in mouseButtonLabels) return mouseButtonLabels[key];
  return key.length === 1 ? key.toUpperCase() : key;
}
