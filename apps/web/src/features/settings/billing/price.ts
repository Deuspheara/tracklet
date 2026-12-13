/**
 * What the two plans cost, as the screen says it. The payment provider's page charges the price
 * set there: change both together.
 */
import { language } from "@/i18n";

/** Euros a month, for the individual plan and for one seat. */
const PRICE = 9;

/** The monthly price of `count` of them, as the reader writes money. */
export const monthly = (count = 1) =>
  new Intl.NumberFormat(language, {
    style: "currency",
    currency: "EUR",
    maximumFractionDigits: 0,
  }).format(PRICE * count);
