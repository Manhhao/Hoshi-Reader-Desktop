(function () {
  const r = window.hoshiReader;
  const input = window.hoshiInput;
  const params = new URLSearchParams(location.search);
  const vertical = params.get("mode") === "vertical";
  const chromium = navigator.userAgent.includes("Chrome/");
  let fontSize = Number(params.get("fs"));
  let horizontalPadding = Number(params.get("hp"));
  let verticalPadding = Number(params.get("vp"));
  let maxWidth = Number(params.get("mw"));
  let maxHeight = Number(params.get("mh"));
  let justify = params.get("j") === "1";
  let avoidBreak = params.get("apb") === "1";
  let advanced = params.get("adv") === "1";
  let lineHeight = Number(params.get("lh"));
  let charSpacing = Number(params.get("cs"));
  let paraSpacing = Number(params.get("ps"));
  let spreadGap = Number(params.get("sp"));
  const furiganaMode = params.get("fm");
  const paragraphMode = params.get("pm") === "1";
  const maxSentencesPerPage = Number(params.get("spp"));
  const splitDialogue = params.get("sd") === "1";
  let centerText = params.get("ct") === "1";
  const pagesRun = params.get("pages");
  const imageSecond = params.get("is2") === "1";
  const pairSrc = params.get("pair");
  let imagePage = false;
  let pairImage = null;
  let textSpeed = params.get("ta") === "1" ? Number(params.get("ts")) : 0;
  input.clickAdvance = paragraphMode && params.get("ca") === "1";
  const fontName = params.get("font");
  const fontFile = params.get("ffile");
  const fontWeight = Number(params.get("fw"));
  const sasayakiTextColor = params.get("stc");
  const sasayakiBackgroundColor = params.get("sbc");
  if (sasayakiTextColor) {
    document.documentElement.style.setProperty("--hoshi-sasayaki-text-color", sasayakiTextColor);
  }
  if (sasayakiBackgroundColor) {
    document.documentElement.style.setProperty(
      "--hoshi-sasayaki-background-color",
      sasayakiBackgroundColor,
    );
  }
  const sasayakiUnderlineColor = params.get("suc");
  if (sasayakiUnderlineColor) {
    document.documentElement.style.setProperty(
      "--hoshi-sasayaki-underline-color",
      sasayakiUnderlineColor,
    );
  }
  const sasayakiUnderlineThickness = params.get("sut");
  if (sasayakiUnderlineThickness) {
    document.documentElement.style.setProperty(
      "--hoshi-sasayaki-underline-thickness",
      `${sasayakiUnderlineThickness}px`,
    );
  }
  const textColor = params.get("tc");
  if (textColor) {
    document.documentElement.style.setProperty("--hoshi-text-color", "#" + textColor);
  }

  input.clickZone = Number(params.get("cz")) / 100;

  let position = 0;
  let restored = false;

  if (fontName && fontFile) {
    const fontStyle = document.createElement("style");
    fontStyle.textContent = `@font-face { font-family: "${fontName}"; ${fontWeight ? "font-weight: 1 1000;" : ""} src: url("/__hoshi/Fonts/${encodeURIComponent(fontFile)}"); }`;
    document.head.appendChild(fontStyle);
  }

  const style = document.createElement("style");
  document.head.appendChild(style);
  let spacers = [];

  function effectivePadding(padding, max, size) {
    if (!max || !size) return padding;
    return Math.max(padding, 100 - (max / size) * 100);
  }

  function applyStyle() {
    const paddingX = effectivePadding(horizontalPadding, maxWidth, window.innerWidth);
    const paddingY = effectivePadding(verticalPadding, maxHeight, window.innerHeight);
    const overlap = vertical && !chromium ? fontSize : 0;
    const spread = spreadGap > 0;
    const pages = spread ? 2 : 1;
    const sideWidth = spread ? spreadGap / 2 : Math.round((paddingX / 200) * window.innerWidth);
    const gap = `${sideWidth * 2}px`;
    const side = `${sideWidth}px`;
    const pageWidth = spread ? `calc(50vw - ${gap})` : `calc(100vw - ${gap})`;
    const imgWidth = `calc(${pageWidth} - 1px)`;
    const half = `calc(50vw + ${side})`;
    const imgHeight = vertical
      ? `calc(${100 - paddingY}vh - ${(overlap * (100 - paddingY)) / 100}px)`
      : `${100 - paddingY}vh`;
    const columns = vertical && chromium
      ? `column-width: 100vh !important; column-height: ${pageWidth} !important; column-wrap: wrap !important; row-gap: ${gap} !important; column-gap: 0 !important;`
      : `-webkit-column-axis: horizontal !important; column-width: ${spread ? imgWidth : "100vw"} !important; column-gap: ${gap} !important;`;
    style.textContent = `
      :root { color-scheme: light dark; }
      :root { ${vertical ? `--hoshi-content-width: ${100 - paddingX}vw` : `--hoshi-content-height: ${100 - paddingY}vh`}; }
      html { background: transparent !important; }
      @media (prefers-color-scheme: light) { :root { --hoshi-text-color: #000; } }
      @media (prefers-color-scheme: dark) { :root { --hoshi-text-color: #fff; } }
      html { -webkit-line-box-contain: block glyphs replaced; }
      html, body {
        overflow: hidden !important;
        height: 100vh !important;
        width: 100vw !important;
        max-height: none !important;
        max-width: none !important;
        margin: 0 !important;
        padding: 0 !important;
        color: var(--hoshi-text-color) !important;
        background-color: transparent !important;
        writing-mode: ${vertical ? "vertical-rl" : "horizontal-tb"} !important;
      }
      body * {
        column-count: auto !important;
        -webkit-column-count: auto !important;
      }
      body {
        box-sizing: border-box !important;
        ${columns}
        column-fill: auto !important;
        -webkit-text-size-adjust: none !important;
        font-family: ${fontName ? `"${fontName}", ` : ""}"Hiragino Mincho ProN", "Yu Mincho", serif !important;
        ${fontWeight ? `font-weight: ${fontWeight} !important;` : ""}
        ${justify ? "" : "text-align: start !important; hanging-punctuation: allow-end !important; line-break: strict !important;"}
        ${advanced ? `line-height: ${lineHeight} !important; letter-spacing: ${charSpacing / 100}em !important;` : ""}
        padding: ${paddingY / 2}vh ${side} !important;
        ${spread && vertical && !chromium ? `padding-left: calc(50vw + ${side}) !important;` : ""}
        ${overlap ? `padding-bottom: calc(${paddingY / 2}vh + ${overlap}px) !important;` : ""}
        ${fontSize ? `font-size: ${fontSize}px !important;` : ""}
      }
      ${avoidBreak ? "p { break-inside: avoid !important; -webkit-column-break-inside: avoid !important; }" : ""}
      ${
        advanced
          ? vertical
            ? `p { margin-right: ${paraSpacing}em !important; margin-left: ${paraSpacing}em !important; }`
            : `p { margin-top: ${paraSpacing}em !important; margin-bottom: ${paraSpacing}em !important; }`
          : ""
      }
      html.hoshi-image-page body {
        display: flex !important;
        align-items: center !important;
        justify-content: center !important;
      }
      ${spread ? imageSideCss(vertical ? half : side, vertical ? side : half) : ""}
      html.hoshi-image-page.hoshi-image-wide body {
        padding-left: ${side} !important;
        padding-right: ${side} !important;
      }
      html.hoshi-image-wide img.block-img,
      html.hoshi-image-wide svg {
        max-width: calc(100vw - ${gap}) !important;
      }
      html.hoshi-image-pair body {
        display: grid !important;
        grid-template-columns: 1fr 1fr;
        column-gap: ${gap};
        align-items: center;
        justify-items: center;
        writing-mode: horizontal-tb !important;
        direction: ${vertical ? "rtl" : "ltr"};
        padding-left: ${side} !important;
        padding-right: ${side} !important;
      }
      .hoshi-image-column {
        display: flex !important;
        align-items: center !important;
        justify-content: center !important;
        width: ${imgWidth} !important;
        height: ${imgHeight} !important;
        margin: 0 !important;
        padding: 0 !important;
        text-indent: 0 !important;
        break-inside: avoid !important;
      }
      .blur-wrapper {
        display: table;
        margin: auto;
        line-height: 0;
        overflow: hidden;
      }
      img.block-img.blurred,
      svg.blurred {
        filter: blur(24px) !important;
        clip-path: inset(0);
      }
      img.block-img.blurred,
      svg.blurred image {
        cursor: pointer;
      }
      img.block-img:not(.blurred),
      svg:not(.blurred) image {
        cursor: zoom-in;
      }
      ${furiganaMode === "Dimmed" ? "ruby > rt, ruby > rp { opacity: 0.4 !important; }" : ""}
      ruby.furigana-hidden > rp,
      ruby.furigana-hidden > rt > * {
        visibility: hidden !important;
      }
      ruby.furigana-hidden {
        cursor: pointer;
      }
      html.edge,
      html.edge * {
        cursor: pointer !important;
      }
      ruby.furigana-hidden > rt {
        color: transparent !important;
        background-image: linear-gradient(rgba(150, 150, 150, 0.75), rgba(150, 150, 150, 0.75)) !important;
        background-size: ${vertical ? "0.14em 100%" : "100% 0.14em"} !important;
        background-position: ${vertical ? "left center" : "center bottom"} !important;
        background-repeat: no-repeat !important;
      }
      img.block-img {
        max-width: ${imgWidth} !important;
        max-height: ${imgHeight} !important;
        width: auto !important;
        height: auto !important;
        display: block !important;
        margin: auto !important;
        break-inside: avoid !important;
        -webkit-column-break-inside: avoid !important;
        object-fit: contain !important;
      }
      svg {
        max-width: ${imgWidth} !important;
        max-height: ${imgHeight} !important;
        width: 100% !important;
        height: 100% !important;
        display: block !important;
        margin: auto !important;
        break-inside: avoid !important;
        -webkit-column-break-inside: avoid !important;
      }
      .hoshi-highlight-yellow { background-color: rgba(239, 209, 56, 0.35) !important; }
      .hoshi-highlight-green { background-color: rgba(152, 220, 129, 0.35) !important; }
      .hoshi-highlight-blue { background-color: rgba(149, 185, 255, 0.35) !important; }
      .hoshi-highlight-pink { background-color: rgba(255, 155, 180, 0.35) !important; }
      .hoshi-highlight-purple { background-color: rgba(197, 175, 251, 0.35) !important; }
      ::highlight(hoshi-search) {
        background-color: rgba(100, 160, 255, 0.4) !important;
        color: inherit;
      }
      ::selection {
        background-color: rgba(160, 160, 160, 0.4) !important;
        color: inherit;
      }
      ruby > rt, ruby > rp {
        -webkit-user-select: none !important;
        user-select: none !important;
      }
      ${chromium ? ".hoshi-sasayaki-cue { box-shadow: 0 0 0 transparent; }" : ""}
      .hoshi-sasayaki-cue.hoshi-sasayaki-active {
        color: var(--hoshi-sasayaki-text-color) !important;
        background-color: var(--hoshi-sasayaki-background-color) !important;
        text-decoration: underline var(--hoshi-sasayaki-underline-color) var(--hoshi-sasayaki-underline-thickness) !important;
        text-underline-position: under right !important;
      }
      ${
        paragraphMode
          ? `body { font-kerning: none !important; }
      p.hoshi-paragraph {
        margin-block-start: 0 !important;
        break-before: column !important;
        -webkit-column-break-before: always !important;
        ${centerText ? "inline-size: fit-content !important; margin-inline: auto !important;" : ""}
      }
      p.hoshi-sentence { text-indent: 0 !important; }
      ::highlight(hoshi-animation) { color: transparent !important; }`
          : ""
      }
    `;

    spacers.forEach((spacer) => spacer.remove());
    spacers = [];
    r.spacer = null;
    r.pagesPerScreen = pages;
    updatePair(spread);
    if (imagePage || (chromium && !spread)) {
      return;
    }
    for (let i = 0; i < pages; i++) {
      const spacer = document.createElement("div");
      spacer.style.cssText = vertical
        ? "display:block;break-inside:avoid;width:100%"
        : `display:block;break-inside:avoid;height:100%;width:${side}`;
      document.body.appendChild(spacer);
      spacers.push(spacer);
    }
    r.spacer = spacers[0];
  }

  function imageSideCss(firstLeft, firstRight) {
    return `html.hoshi-image-page body {
        padding-left: ${firstLeft} !important;
        padding-right: ${firstRight} !important;
      }
      html.hoshi-image-page.hoshi-image-second body {
        padding-left: ${firstRight} !important;
        padding-right: ${firstLeft} !important;
      }`;
  }

  function setupImagePage() {
    const images = document.querySelectorAll("img.block-img, svg image");
    if (images.length !== 1 || document.body.innerText.trim()) return;
    const image = images[0];
    const size = image.getBBox?.() ?? { width: image.naturalWidth, height: image.naturalHeight };
    document.body.replaceChildren(image.ownerSVGElement || image.closest(".blur-wrapper") || image);
    imagePage = true;
    const root = document.documentElement;
    root.classList.add("hoshi-image-page");
    root.classList.toggle("hoshi-image-wide", size.width > size.height);
    root.classList.toggle("hoshi-image-second", imageSecond);
    applyStyle();
  }

  function updatePair(spread) {
    const paired = imagePage && spread && !!pairSrc;
    document.documentElement.classList.toggle("hoshi-image-pair", paired);
    if (paired && !pairImage) {
      pairImage = document.createElement("img");
      pairImage.src = pairSrc;
      pairImage.className = "block-img";
      document.body.append(pairImage);
      input.setupImage(pairImage, pairImage.src, true);
    } else if (!paired && pairImage) {
      (pairImage.closest(".blur-wrapper") || pairImage).remove();
      pairImage = null;
    }
  }

  function imagePageStarts() {
    if (!imagePage) return null;
    const root = document.documentElement.classList;
    const both = r.pagesPerScreen > 1 && (root.contains("hoshi-image-pair") || root.contains("hoshi-image-wide"));
    return both ? [0, 0] : [0];
  }

  function markColumnImages() {
    const pageOf = (rect) => Math.floor(r.pageOffset(rect, vertical) / (r.pageWidth / r.pagesPerScreen));
    const textPage = (block, forward) => {
      const walker = r.createWalker();
      walker.currentNode = block;
      const range = document.createRange();
      let node;
      while ((node = forward ? walker.nextNode() : walker.previousNode())) {
        range.selectNodeContents(node);
        const rects = [...range.getClientRects()].filter((rect) => rect.width && rect.height);
        if (rects.length) return pageOf(forward ? rects[0] : rects[rects.length - 1]);
      }
    };
    document.querySelectorAll("img.block-img").forEach((image) => {
      const block = (image.closest(".blur-wrapper") || image).parentElement;
      if (block === document.body || block.children.length !== 1 || block.innerText.trim()) return;
      const page = pageOf(image.getBoundingClientRect());
      if (textPage(block, false) !== page && textPage(block, true) !== page) {
        block.classList.add("hoshi-image-column");
      }
    });
  }

  function syncPageSize() {
    const rect = document.documentElement.getBoundingClientRect();
    r.pageWidth = rect.width || window.innerWidth;
    r.pageHeight = rect.height || window.innerHeight;
  }

  function sized() {
    syncPageSize();
    return r.pageWidth > 0 && r.pageHeight > 0;
  }

  function whenSized() {
    if (sized()) return Promise.resolve();
    return new Promise((resolve) => {
      const observer = new ResizeObserver(() => {
        if (!sized()) return;
        observer.disconnect();
        clearTimeout(timer);
        resolve();
      });
      observer.observe(document.documentElement);
      const timer = setTimeout(() => {
        observer.disconnect();
        resolve();
      }, 1500);
    });
  }

  function nodeAtProgress(p) {
    let total = 0;
    let node;
    let walker = r.createWalker();
    while ((node = walker.nextNode())) total += r.countChars(node.textContent);
    if (total <= 0) return null;
    const target = Math.ceil(total * p);
    let sum = 0;
    walker = r.createWalker();
    while ((node = walker.nextNode())) {
      sum += r.countChars(node.textContent);
      if (sum > target) return node;
    }
    return null;
  }

  function alignToNode(node) {
    const ctx = r.getScrollContext();
    if (ctx.pageSize <= 0 || !node) return;
    const range = document.createRange();
    range.setStart(node, 0);
    range.setEnd(node, Math.min(1, node.textContent.length));
    const rect = r.getRect(range);
    const cur = Math.abs(ctx.scrollEl.scrollLeft);
    const anchor =
      (ctx.vertical ? r.pageWidth - (rect.left + rect.right) / 2 : (rect.left + rect.right) / 2) + cur;
    const target = r.alignToPage(ctx, anchor);
    window.lastPageScroll = target;
    r.setScrollOffset(ctx, target);
    showAnchorMarker(node);
  }

  function showAnchorMarker(node) {
    if (!node) return;
    let container = node;
    if (container.parentElement) {
      container = container.parentElement.closest("p") || container.parentElement;
    }
    const paraRange = document.createRange();
    paraRange.selectNode(container);
    const paraRect = paraRange.getBoundingClientRect();
    const range = document.createRange();
    range.setStart(node, 0);
    range.setEnd(node, Math.min(1, node.textContent.length));
    const rect = r.getRect(range);
    if (!rect || (rect.width === 0 && rect.height === 0)) return;
    const bodyStyle = window.getComputedStyle(document.body);
    parent.postMessage(
      {
        hoshi: "marker",
        x: vertical ? paraRect.right : paraRect.left,
        y: (rect.top + rect.bottom) / 2,
        inset: parseFloat(vertical ? bodyStyle.paddingTop : bodyStyle.paddingLeft) || 0,
      },
      "*",
    );
  }

  function updateMarker() {
    showAnchorMarker(nodeAtProgress(position));
  }

  applyStyle();
  syncPageSize();
  r.registerCopyText();

  if (furiganaMode === "Toggle") {
    document.querySelectorAll("ruby").forEach((ruby) => {
      if (ruby.querySelector("rt")) ruby.classList.add("furigana-hidden");
    });
  } else if (furiganaMode === "Hidden") {
    document.querySelectorAll("rt").forEach((rt) => rt.remove());
  }

  window.webkit = {
    messageHandlers: {
      restoreCompleted: {
        postMessage: () => {
          document.documentElement.style.transition = "opacity 200ms ease";
          document.documentElement.style.opacity = "1";
          animateText();
          parent.postMessage({ hoshi: "positioned" }, "*");
        },
      },
      textSelected: { postMessage: (d) => parent.postMessage({ hoshi: "selected", ...d }, "*") },
      pageChanged: { postMessage: (page) => parent.postMessage({ hoshi: "page", page }, "*") },
    },
  };

  let resizeAnchor = null;
  let resizeTimer = 0;
  let lastPageWidth = 0;
  let lastPageHeight = 0;

  function handleViewportChange() {
    if (!sized()) return;
    if (r.pageWidth === lastPageWidth && r.pageHeight === lastPageHeight) return;
    lastPageWidth = r.pageWidth;
    lastPageHeight = r.pageHeight;
    applyStyle();
    layoutParagraphs();
    if (!restored) return;
    if (!resizeAnchor) resizeAnchor = nodeAtProgress(position);
    alignToNode(resizeAnchor);
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(() => (resizeAnchor = null), 150);
  }

  window.addEventListener("resize", handleViewportChange);
  new ResizeObserver(handleViewportChange).observe(document.documentElement);

  function applyCues(cues) {
    if (!cues) return;
    r.applySasayakiCues(cues);
  }

  function restyle(m) {
    const anchor = nodeAtProgress(position);
    fontSize = m.fs;
    horizontalPadding = m.hp;
    verticalPadding = m.vp;
    maxWidth = m.mw;
    maxHeight = m.mh;
    justify = m.j;
    avoidBreak = m.apb;
    advanced = m.adv;
    lineHeight = m.lh;
    charSpacing = m.cs;
    paraSpacing = m.ps;
    centerText = m.ct;
    spreadGap = m.sp;
    applyStyle();
    syncPageSize();
    layoutParagraphs();
    alignToNode(anchor);
    if (restored) r.notifyPageChanged();
  }

  function layoutParagraphs() {
    if (!paragraphMode) return;
    window.hoshiParagraph.finishTextAnimation();
    window.hoshiParagraph.layoutParagraphs();
  }

  function animateText() {
    if (paragraphMode && textSpeed) window.hoshiParagraph.animateText(textSpeed);
  }

  function turn(dir) {
    if (!sized()) return;
    window.hoshiHighlights.clearSearchHighlight();
    window.hoshiParagraph.finishTextAnimation();
    if (r.paginate(dir) === "limit") {
      parent.postMessage({ hoshi: "boundary", dir }, "*");
    } else {
      if (dir === "forward") animateText();
      position = r.calculateProgress();
      updateMarker();
      parent.postMessage({ hoshi: "progress", frac: position, dir }, "*");
    }
  }

  window.addEventListener(
    "wheel",
    (e) => {
      e.preventDefault();
      parent.postMessage({ hoshi: "wheel", dx: e.deltaX, dy: e.deltaY }, "*");
    },
    { passive: false },
  );

  function commitProgress(value, jump) {
    position = value;
    updateMarker();
    parent.postMessage({ hoshi: "progress", frac: position, jump }, "*");
  }

  let bookmarking = false;
  let bookmarkTarget = null;
  let bookmarkTints = [];
  const bookmarkCursorStyle = document.createElement("style");
  bookmarkCursorStyle.textContent =
    "html.hoshi-bookmarking, html.hoshi-bookmarking * { cursor: crosshair !important; }";
  document.head.appendChild(bookmarkCursorStyle);

  function rectContains(rect, x, y) {
    return x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom;
  }

  function bookmarkContainerAt({ x, y }) {
    const paragraph = document.elementFromPoint(x, y)?.closest("p");
    const container = paragraph?.textContent.trim()
      ? paragraph
      : window.hoshiSelection.getCharacterAtPoint(x, y)?.node.parentElement;
    if (!container) return null;
    return bookmarkBoxes(container).some((box) => rectContains(box, x, y)) ? container : null;
  }

  function bookmarkProgress(container) {
    const walker = r.createWalker();
    let total = 0;
    let start = null;
    let node;
    while ((node = walker.nextNode())) {
      const length = r.countChars(node.textContent);
      if (start === null && length && container.contains(node)) start = total;
      total += length;
    }
    return start === null ? null : Math.max(0, start - 0.5) / total;
  }

  function bookmarkBoxes(container) {
    const range = document.createRange();
    range.selectNodeContents(container);
    const textRects = [...range.getClientRects()].filter((rect) => rect.width && rect.height);

    return [...container.getClientRects()].flatMap((box) => {
      const rects = textRects.filter((rect) =>
        rectContains(box, (rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2),
      );
      if (!rects.length) return [];
      return [
        {
          left: Math.min(...rects.map((rect) => rect.left)),
          right: Math.max(...rects.map((rect) => rect.right)),
          top: Math.min(...rects.map((rect) => rect.top)),
          bottom: Math.max(...rects.map((rect) => rect.bottom)),
        },
      ];
    });
  }

  function createBookmarkTints(container) {
    return bookmarkBoxes(container).map(({ left, right, top, bottom }) => {
      const tint = document.createElement("div");
      tint.style.cssText =
        "position: fixed; z-index: -1; pointer-events: none; background: rgba(160, 160, 160, 0.2);" +
        `left: ${left}px; top: ${top}px; width: ${right - left}px; height: ${bottom - top}px;`;
      document.documentElement.appendChild(tint);
      return tint;
    });
  }

  function showBookmarkTarget(container) {
    if (container === bookmarkTarget) return;
    bookmarkTarget = container;
    bookmarkTints.forEach((tint) => tint.remove());
    bookmarkTints = container ? createBookmarkTints(container) : [];
  }

  function setBookmarking(enabled) {
    bookmarking = enabled;
    document.documentElement.classList.toggle("hoshi-bookmarking", enabled);
    if (enabled) {
      window.hoshiSelection.clearSelection();
    } else {
      showBookmarkTarget(null);
    }
  }

  function swallowBookmarkEvent(e) {
    if (!bookmarking) return false;
    e.preventDefault();
    e.stopImmediatePropagation();
    return true;
  }

  function onBookmarkMove(e) {
    if (!bookmarking) return;
    e.stopImmediatePropagation();
    showBookmarkTarget(bookmarkContainerAt({ x: e.clientX, y: e.clientY }));
  }

  function onBookmarkRelease(e) {
    if (!swallowBookmarkEvent(e)) return;
    if (e.button === 0) {
      const container = bookmarkContainerAt({ x: e.clientX, y: e.clientY });
      const progress = container && bookmarkProgress(container);
      if (progress === null) return;
      commitProgress(progress, true);
    }
    setTimeout(() => setBookmarking(false));
  }

  function onBookmarkKey(e) {
    if (e.key === "Escape" && swallowBookmarkEvent(e)) setBookmarking(false);
  }

  window.addEventListener("mousemove", onBookmarkMove, true);
  window.addEventListener("mouseup", onBookmarkRelease, true);
  window.addEventListener("keydown", onBookmarkKey, true);
  for (const type of ["mousedown", "click", "dblclick", "auxclick", "contextmenu"]) {
    window.addEventListener(type, swallowBookmarkEvent, true);
  }
  window.addEventListener("resize", () => showBookmarkTarget(null));
  document.body.addEventListener("scroll", () => showBookmarkTarget(null), { passive: true });

  window.addEventListener("message", (e) => {
    const m = e.data;
    switch (m?.hoshi) {
      case "reader-hotkeys":
        input.readerHotkeys = m.keys;
        break;
      case "track-mouse":
        input.trackMouse = m.enabled;
        break;
      case "turn":
        turn(m.dir);
        break;
      case "bookmark-mode":
        if (restored) setBookmarking(!bookmarking);
        break;
      case "restore":
        position = m.progress;
        applyCues(m.cues);
        if (m.highlights) window.hoshiHighlights.applyHighlights(m.highlights);
        r.restoreProgress(m.progress).then(() => {
          restored = true;
          requestAnimationFrame(() => requestAnimationFrame(updateMarker));
        });
        break;
      case "fragment":
        applyCues(m.cues);
        if (m.highlights) window.hoshiHighlights.applyHighlights(m.highlights);
        r.jumpToFragment(m.fragment).then(() => {
          restored = true;
          commitProgress(r.calculateProgress(), true);
        });
        break;
      case "restyle":
        restyle(m);
        break;
      case "create-highlight": {
        const selection = window.getSelection();
        selection.removeAllRanges();
        selection.addRange(input.highlightRange);
        input.highlightRange = null;
        const result = window.hoshiHighlights.createHighlight(m.color, m.id);
        if (result) parent.postMessage({ hoshi: "highlight-created", id: m.id, color: m.color, result }, "*");
        break;
      }
      case "remove-highlight":
        window.hoshiHighlights.removeHighlight(m.id);
        break;
      case "search-highlight":
        window.hoshiHighlights.showSearchHighlight(m.offset, m.length);
        break;
      case "highlight":
        window.hoshiSelection.highlightSelection(m.count);
        break;
      case "textcolor":
        if (m.tc) {
          document.documentElement.style.setProperty("--hoshi-text-color", m.tc);
        } else {
          document.documentElement.style.removeProperty("--hoshi-text-color");
        }
        break;
      case "clear-selection":
        window.hoshiSelection.clearSelection();
        break;
      case "sasayaki-colors":
        document.documentElement.style.setProperty("--hoshi-sasayaki-text-color", m.text);
        document.documentElement.style.setProperty(
          "--hoshi-sasayaki-background-color",
          m.background,
        );
        document.documentElement.style.setProperty(
          "--hoshi-sasayaki-underline-color",
          m.underline,
        );
        document.documentElement.style.setProperty(
          "--hoshi-sasayaki-underline-thickness",
          `${m.thickness}px`,
        );
        break;
      case "sasayaki-highlight": {
        const progress = r.highlightSasayakiCue(m.id, m.reveal);
        if (typeof progress === "number") commitProgress(progress);
        break;
      }
      case "sasayaki-clear":
        r.clearSasayakiCue();
        break;
      case "sasayaki-cues":
        applyCues(m.cues);
        break;
      case "text-animation":
        textSpeed = m.speed;
        if (!textSpeed) window.hoshiParagraph.finishTextAnimation();
        break;
      case "click-advance":
        input.clickAdvance = paragraphMode && m.enabled;
        break;
      case "page-cues":
        parent.postMessage({ hoshi: "page-cues", ids: window.hoshiParagraph.pageSasayakiCues(), play: m.play }, "*");
        break;
      case "sasayaki-image": {
        const result = r.scrollToSasayakiImage(m.index);
        if (typeof result?.progress === "number") commitProgress(result.progress);
        parent.postMessage({ hoshi: "sasayaki-image-result", paused: result !== null }, "*");
        break;
      }
    }
  });

  input.setupImages()
    .then(setupImagePage)
    .then(whenSized)
    .then(() => r.awaitFonts().then(() => {
      if (!paragraphMode) {
        markColumnImages();
        return;
      }
      if (maxSentencesPerPage > 0) window.hoshiParagraph.splitSentences(maxSentencesPerPage, splitDialogue);
      layoutParagraphs();
    }))
    .then(() => {
      if (!pagesRun) {
        parent.postMessage({ hoshi: "ready" }, "*");
        return;
      }
      r.awaitFonts().then(() => {
        r.buildNodeOffsets();
        parent.postMessage({ hoshi: "pages", run: pagesRun, starts: imagePageStarts() ?? r.calculatePageStarts() }, "*");
      });
    });
})();
