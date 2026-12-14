import { persisted } from "./persisted.svelte";
import { isMac } from "./platform";

export type FuriganaMode = "Off" | "Dimmed" | "Toggle" | "Hidden";
export type ThemeName = "System" | "Light" | "Dark" | "Sepia" | "Custom";
export type UiTheme = "System" | "Light" | "Dark";
export type ProgressCount = "Off" | "Characters" | "Pages";

export type CustomTheme = {
  name: string;
  uiTheme: UiTheme;
  backgroundColor: string;
  textColor: string;
  infoColor: string;
};

export const defaultFonts = isMac
  ? ["Hiragino Mincho ProN", "Hiragino Kaku Gothic ProN"]
  : ["Yu Mincho", "Yu Gothic", "Noto Serif JP", "Noto Sans JP"];

export type ReaderConfig = {
  theme: ThemeName;
  selectedFont: string;
  selectedFontFile: string;
  fontWeights: Record<string, number>;
  systemLightSepia: boolean;
  sepiaInvertInDark: boolean;
  customThemes: CustomTheme[];
  customTheme: number;
  verticalWriting: boolean;
  paragraphMode: boolean;
  maxSentencesPerPage: number;
  splitDialogue: boolean;
  paragraphCenterText: boolean;
  continuousMode: boolean;
  textAnimation: boolean;
  textSpeed: number;
  clickToAdvance: boolean;
  paragraphHideBookmark: boolean;
  fontSize: number;
  furiganaMode: FuriganaMode;
  horizontalPadding: number;
  verticalPadding: number;
  maxWidth: number;
  maxHeight: number;
  avoidPageBreak: boolean;
  justifyText: boolean;
  blurImages: boolean;
  layoutAdvanced: boolean;
  spreadLayout: boolean;
  spreadTopProgress: boolean;
  spreadChapterTitle: boolean;
  lineHeight: number;
  characterSpacing: number;
  paragraphSpacing: number;
  showProgress: boolean;
  showChapterProgress: boolean;
  progressCount: ProgressCount;
  showPercentage: boolean;
  showStatisticsToggle: boolean;
  showReadingSpeed: boolean;
  showReadingTime: boolean;
  openInFullscreen: boolean;
  popupWidth: number;
  popupHeight: number;
  popupScale: number;
  popupActionBar: boolean;
  popupDisableTransparency: boolean;
};

const defaults: ReaderConfig = {
  theme: "System",
  selectedFont: defaultFonts[0],
  selectedFontFile: "",
  fontWeights: {},
  systemLightSepia: false,
  sepiaInvertInDark: false,
  customThemes: [{
    name: "Default",
    uiTheme: "System",
    backgroundColor: "#ffffff",
    textColor: "#000000",
    infoColor: "#999999",
  }],
  customTheme: 0,
  verticalWriting: true,
  paragraphMode: false,
  maxSentencesPerPage: 0,
  splitDialogue: false,
  paragraphCenterText: false,
  continuousMode: false,
  textAnimation: false,
  textSpeed: 35,
  clickToAdvance: false,
  paragraphHideBookmark: true,
  fontSize: 22,
  furiganaMode: "Off",
  horizontalPadding: 0,
  verticalPadding: 0,
  maxWidth: 0,
  maxHeight: 0,
  avoidPageBreak: false,
  justifyText: false,
  blurImages: false,
  layoutAdvanced: false,
  spreadLayout: false,
  spreadTopProgress: true,
  spreadChapterTitle: false,
  lineHeight: 1.65,
  characterSpacing: 0,
  paragraphSpacing: 0,
  showProgress: true,
  showChapterProgress: false,
  progressCount: "Characters",
  showPercentage: true,
  showStatisticsToggle: false,
  showReadingSpeed: false,
  showReadingTime: false,
  openInFullscreen: false,
  popupWidth: 400,
  popupHeight: 300,
  popupScale: 1.0,
  popupActionBar: false,
  popupDisableTransparency: false,
};

const store = persisted<ReaderConfig>("reader.config", defaults);

export const readerConfig = store.config;
export const saveReaderConfig = store.save;

type LegacyReaderConfig = ReaderConfig & {
  showCharacters?: boolean;
  uiTheme?: UiTheme;
  customBackgroundColor?: string;
  customTextColor?: string;
  customInfoColor?: string;
};

const legacy = readerConfig as LegacyReaderConfig;
if (legacy.customBackgroundColor !== undefined) {
  readerConfig.customThemes = [{
    name: "Default",
    uiTheme: legacy.uiTheme ?? "System",
    backgroundColor: legacy.customBackgroundColor,
    textColor: legacy.customTextColor ?? "#000000",
    infoColor: legacy.customInfoColor ?? "#999999",
  }];
  delete legacy.uiTheme;
  delete legacy.customBackgroundColor;
  delete legacy.customTextColor;
  delete legacy.customInfoColor;
  saveReaderConfig();
}

if (legacy.showCharacters !== undefined) {
  if (!legacy.showCharacters) readerConfig.progressCount = "Off";
  delete legacy.showCharacters;
  saveReaderConfig();
}
