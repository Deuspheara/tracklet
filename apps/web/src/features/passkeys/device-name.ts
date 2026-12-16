import { t } from "@/i18n";

const BROWSERS = [
  [/Edg\//, "Edge"],
  [/Firefox\/|FxiOS/, "Firefox"],
  [/Chrome\/|CriOS/, "Chrome"],
  [/Safari\//, "Safari"],
] as const;

const SYSTEMS = [
  [/iPhone/, "iPhone"],
  [/iPad/, "iPad"],
  [/Android/, "Android"],
  [/Mac OS X/, "Mac"],
  [/Windows/, "Windows"],
  [/Linux/, "Linux"],
] as const;

/** A first name for a new passkey, from what the browser says it is; renamed at will. */
export function deviceName(agent = navigator.userAgent) {
  const browser = BROWSERS.find(([says]) => says.test(agent))?.[1];
  const system = SYSTEMS.find(([says]) => says.test(agent))?.[1];
  return browser && system ? t("passkey.device", { browser, system }) : "";
}
