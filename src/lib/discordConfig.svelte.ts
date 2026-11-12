import { persisted } from "./persisted.svelte";

export type DiscordConfig = {
  richPresence: boolean;
  showTitle: boolean;
  showCharacters: boolean;
  showReadingSpeed: boolean;
  showPlaybackProgress: boolean;
};

const defaults: DiscordConfig = {
  richPresence: false,
  showTitle: true,
  showCharacters: true,
  showReadingSpeed: true,
  showPlaybackProgress: true,
};

const store = persisted<DiscordConfig>("discord.config", defaults);

export const discordConfig = store.config;
export const saveDiscordConfig = store.save;
