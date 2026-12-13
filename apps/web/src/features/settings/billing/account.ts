/**
 * What the server counts and sells for the signed-in account (`/api/web/billing`). A server that
 * limits nothing says `enabled: false`, and none of this is shown. The prices the screen says are
 * in `price.ts`.
 */
import { useQuery } from "@tanstack/react-query";
import { errorMessage, errorStatus } from "@/api/errors";
import { billingStatusOptions } from "@/api/generated/@tanstack/react-query.gen";
import { type Language, language, t } from "@/i18n";

/**
 * A payment is made on another page and no event reports it, so where the plan or the credits are
 * read (`fresh`) it is asked again on each visit. The shell, on every screen, keeps its answer: the
 * way back from a payment loads the app anew.
 */
export const useBillingStatus = ({
  fresh = false,
  refetchInterval,
}: {
  fresh?: boolean;
  refetchInterval?: () => number | false;
} = {}) =>
  useQuery({
    ...billingStatusOptions(),
    staleTime: fresh ? 0 : KEPT,
    refetchOnWindowFocus: fresh,
    refetchInterval,
  });

const KEPT = 5 * 60 * 1000;

const MB = 1024 * 1024;

/** `512 MB`, `1.5 GB`, as the reader writes numbers. */
export function size(bytes: number, to: Language = language): string {
  const [amount, unit] =
    bytes >= 1024 * MB ? [bytes / (1024 * MB), "gigabyte"] : [bytes / MB, "megabyte"];
  return new Intl.NumberFormat(to, { style: "unit", unit, maximumFractionDigits: 1 }).format(
    amount,
  );
}

/** Why a payment page could not be opened. */
export function refusal(error: unknown, asked: "plan" | "credits" | "portal"): string {
  switch (errorStatus(error)) {
    case 404:
      return t(asked === "portal" ? "billing.error.nothingBought" : "billing.error.notSold");
    // The server says which of its reasons it is.
    case 409:
      return errorMessage(error);
    default:
      return t("billing.error.provider");
  }
}
