<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { ClipboardPaste, Search } from "@lucide/svelte";
  import Popup from "./Popup.svelte";
  import PageHeader from "./PageHeader.svelte";
  import { dictConfig, frequencySortDictionary, saveDictConfig } from "./dictConfig.svelte";
  import { hotkeyConfig, keyboardHotkey, readerHotkeys } from "./hotkeyConfig.svelte";
  import { convertToKana, convertToKanaIME } from "./kana";
  import { readerConfig } from "./readerConfig.svelte";
  import { calculatePopupLayout, type PopupPlacement } from "./popupLayout";
  import { cursorExitHider } from "./popupHover";
  import type {
    FontInfo,
    KanjiResponse,
    LookupEntry,
    LookupResponse,
    MineContent,
    PopupAnkiConfig,
    SelectionRect,
  } from "./types";

  type PopupInstance = {
    id: string;
    entries: LookupEntry[];
    styles: Record<string, string>;
    placement: PopupPlacement;
    sentence: string;
    clozeOffset: number | null;
  };

  let { active }: { active: boolean } = $props();

  let query = $state("");
  let searchText = $state("");
  let entries = $state<LookupEntry[]>([]);
  let styles = $state<Record<string, string>>({});
  let popups = $state<PopupInstance[]>([]);
  let popupAnki = $state<PopupAnkiConfig | null>(null);
  let importedFonts = $state<FontInfo[]>([]);
  let clozeOffset = $state<number | null>(null);
  let paneEl = $state<HTMLDivElement | null>(null);
  let paneView = $state<Popup>();
  let popupViews = $state<Popup[]>([]);
  let lookupSeq = 0;
  const hider = cursorExitHider(closePopups);

  function lookup(text: string): Promise<LookupResponse> {
    return invoke<LookupResponse>("lookup", {
      text,
      maxResults: dictConfig.maxResults,
      scanLength: dictConfig.scanLength,
      frequencySortOrder: dictConfig.frequencySortOrder,
      frequencySortDictionary: frequencySortDictionary(),
    });
  }

  function placePopup(rect: SelectionRect): PopupPlacement {
    return calculatePopupLayout(
      rect,
      { width: window.innerWidth, height: window.innerHeight },
      readerConfig.popupWidth,
      readerConfig.popupHeight,
      false,
    );
  }

  function resetResults() {
    searchText = "";
    entries = [];
    styles = {};
  }

  function closePopups(keep = 0) {
    lookupSeq++;
    popups = popups.slice(0, keep);
  }

  async function runLookup() {
    closePopups();
    clozeOffset = null;
    const trimmed = query.trim();
    const seq = lookupSeq;
    if (!trimmed) {
      resetResults();
      return;
    }
    const response = await lookup(trimmed);
    if (seq !== lookupSeq) return;
    popupAnki = await invoke<PopupAnkiConfig>("anki_config");
    if (seq !== lookupSeq) return;
    searchText = trimmed;
    entries = response.entries;
    styles = response.styles;
  }

  function clearResults() {
    closePopups();
    resetResults();
  }

  async function paneRedirect(text: string): Promise<LookupResponse> {
    closePopups();
    const response = await lookup(text);
    if (response.entries.length) {
      clozeOffset = searchText.endsWith(text) ? searchText.length - text.length : null;
    }
    return response;
  }

  function redirectKanji(character: string): Promise<KanjiResponse | null> {
    return invoke<KanjiResponse | null>("lookup_kanji", { character });
  }

  async function openPopup(
    index: number,
    text: string,
    sentence: string | null,
    offset: number | null,
    rect: SelectionRect | null,
  ): Promise<number | null> {
    hider.cancel();
    const seq = ++lookupSeq;
    const response = await lookup(text);
    if (seq !== lookupSeq || !response.entries.length) return null;
    popupAnki = await invoke<PopupAnkiConfig>("anki_config");
    if (seq !== lookupSeq) return null;
    const base = index < 0 ? paneEl?.getBoundingClientRect() : null;
    const parent = index < 0
      ? { left: base?.left ?? 0, top: base?.top ?? 0, width: base?.width ?? 0 }
      : {
          left: popups[index].placement.left,
          top: popups[index].placement.top,
          width: popups[index].placement.width,
        };
    const screenRect = rect
      ? { x: parent.left + rect.x, y: parent.top + rect.y, width: rect.width, height: rect.height }
      : { x: parent.left, y: parent.top, width: parent.width, height: 0 };
    popups = [
      ...popups.slice(0, index + 1),
      {
        id: popups[index + 1]?.id ?? crypto.randomUUID(),
        entries: response.entries,
        styles: response.styles,
        placement: placePopup(screenRect),
        sentence: sentence ?? (index < 0 ? searchText : popups[index].sentence),
        clozeOffset: sentence !== null ? offset : index < 0 ? clozeOffset : popups[index].clozeOffset,
      },
    ];
    return [...response.entries[0].matched].length;
  }

  function mineEntry(
    content: MineContent,
    sentence: string,
    offset: number | null,
  ): Promise<boolean> {
    return invoke<boolean>("anki_mine", {
      content,
      context: {
        sentence,
        clozeOffset: offset,
        documentTitle: null,
        bookId: null,
      },
      slotIndex: Number(content.slotIndex) || 0,
    });
  }

  function checkDuplicates(fields: Record<string, string>): Promise<boolean[]> {
    return invoke<boolean[]>("anki_check_duplicates", { fields });
  }

  function showNotes(fields: Record<string, string>) {
    invoke("anki_show_notes", { fields, slotIndex: Number(fields.slotIndex) || 0 });
  }

  $effect(() => {
    if (!active || !dictConfig.clipboardMonitor) return;
    let stopped = false;
    (async () => {
      let since: number | null = null;
      while (!stopped) {
        const [count, text]: [number, string | null] = await invoke("clipboard_text", { since });
        if (stopped) return;
        since = count;
        if (text?.trim()) {
          query = text.trim();
          runLookup();
        }
        await new Promise((resolve) => setTimeout(resolve, 300));
      }
    })();
    return () => {
      stopped = true;
    };
  });

  const popupHotkeys = $derived(
    readerHotkeys.filter((binding) => binding.section === "Popup").map(({ key }) => hotkeyConfig[key]).filter(Boolean),
  );

  function onPopupHotkey(key: string, repeat = false) {
    const view = popups.length ? popupViews[popups.length - 1] : paneView;
    if (key === hotkeyConfig.previousEntry || key === hotkeyConfig.nextEntry) {
      view?.entryAction(key === hotkeyConfig.previousEntry ? "previous" : "next");
      return;
    }
    if (repeat) return;
    if (key === hotkeyConfig.mineEntry1) view?.entryAction("mine", 0);
    else if (key === hotkeyConfig.mineEntry2) view?.entryAction("mine", 1);
    else if (key === hotkeyConfig.mineEntry3) view?.entryAction("mine", 2);
    else if (key === hotkeyConfig.playEntryAudio) view?.entryAction("audio");
  }

  function onKey(e: KeyboardEvent) {
    if (e.defaultPrevented || e.isComposing || document.querySelector("dialog[open]")) return;
    const target = e.target as HTMLElement;
    if (target.closest("input, textarea, select, [contenteditable]")) return;
    const key = keyboardHotkey(e, popupHotkeys);
    const control = target.closest("button, a, [role='button'], summary");
    if (!popupHotkeys.includes(key) || (control && [" ", "Enter", "Tab"].includes(e.key))) return;
    e.preventDefault();
    onPopupHotkey(key, e.repeat);
  }

  $effect(() => {
    if (!active) return;
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  invoke<FontInfo[]>("list_fonts").then((fonts) => (importedFonts = fonts));
</script>

<div class="flex h-full flex-col bg-base-100">
  <PageHeader title="Dictionary">
    <label class="input input-sm min-w-0 flex-1">
      <Search class="size-4 text-base-content/50" />
      <input
        type="search"
        lang="ja"
        autocomplete="off"
        autocapitalize="off"
        spellcheck="false"
        value={query}
        oninput={(e) => {
          const input = e.currentTarget;
          if (dictConfig.convertRomajiToKana && e instanceof InputEvent && !e.isComposing) {
            const { kanaString, newSelectionStart } = convertToKanaIME(input.value, input.selectionStart!);
            input.value = kanaString;
            input.setSelectionRange(newSelectionStart, newSelectionStart);
          }
          query = input.value;
        }}
        onfocus={() => {
          if (dictConfig.autoSwitchJapaneseIME) invoke("set_japanese_ime", { enable: true });
        }}
        onblur={() => {
          if (dictConfig.autoSwitchJapaneseIME) invoke("set_japanese_ime", { enable: false });
        }}
        onkeydown={(e) => {
          if (e.key !== "Enter" || e.isComposing || e.keyCode === 229) return;
          e.preventDefault();
          if (dictConfig.convertRomajiToKana) query = convertToKana(query);
          e.currentTarget.blur();
          runLookup();
        }}
      />
    </label>
    <button
      class="btn btn-sm btn-square {dictConfig.clipboardMonitor ? 'btn-neutral btn-active' : 'btn-ghost'}"
      title="Clipboard Monitor"
      onclick={() => {
        dictConfig.clipboardMonitor = !dictConfig.clipboardMonitor;
        saveDictConfig();
      }}
    >
      <ClipboardPaste class="size-4" />
    </button>
  </PageHeader>

  <div class="min-h-0 flex-1" bind:this={paneEl}>
    <Popup
      bind:this={paneView}
      {entries}
      {styles}
      fonts={importedFonts}
      anki={popupAnki}
      dict={dictConfig}
      scale={readerConfig.popupScale}
      actionBar={false}
      scanModifier={hotkeyConfig.scanModifier}
      scanDelay={hotkeyConfig.scanDelay}
      clickLookup={hotkeyConfig.clickLookup}
      readerHotkeys={popupHotkeys}
      onReaderHotkey={onPopupHotkey}
      disableTransparency
      fill
      hasChild={popups.length > 0}
      {searchText}
      searchTextSize={dictConfig.searchTextSize}
      onRedirect={paneRedirect}
      onKanjiRedirect={redirectKanji}
      onSelected={(text, sentence, offset, rect) => openPopup(-1, text, sentence, offset, rect)}
      onPress={() => closePopups()}
      onClose={clearResults}
      onHover={() => hider.hover(-1)}
      onMine={(content) => mineEntry(content, searchText, clozeOffset)}
      onDuplicateCheck={checkDuplicates}
      onShowNotes={showNotes}
    />
  </div>
</div>

{#each popups as popup, i (popup.id)}
  <Popup
    bind:this={popupViews[i]}
    entries={popup.entries}
    styles={popup.styles}
    fonts={importedFonts}
    anki={popupAnki}
    dict={dictConfig}
    scale={readerConfig.popupScale}
    actionBar={readerConfig.popupActionBar}
    scanModifier={hotkeyConfig.scanModifier}
    scanDelay={hotkeyConfig.scanDelay}
    clickLookup={hotkeyConfig.clickLookup}
    readerHotkeys={popupHotkeys}
    onReaderHotkey={onPopupHotkey}
    disableTransparency={readerConfig.popupDisableTransparency}
    hasChild={i < popups.length - 1}
    placement={popup.placement}
    zIndex={30 + i}
    onRedirect={lookup}
    onKanjiRedirect={redirectKanji}
    onSelected={(text, sentence, offset, rect) => openPopup(i, text, sentence, offset, rect)}
    onPress={() => closePopups(i + 1)}
    onClose={() => closePopups(i)}
    onHover={(over) => hider.hover(over ? i : -1)}
    onMine={(content) => mineEntry(content, popup.sentence, popup.clozeOffset)}
    onDuplicateCheck={checkDuplicates}
    onShowNotes={showNotes}
  />
{/each}
