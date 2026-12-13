import { expect, test, vi } from "vitest";

vi.hoisted(() => {
  Object.defineProperty(navigator, "languages", { value: ["fr-FR"], configurable: true });
});

const { ApiError } = await import("@/api/errors");
const { refusal } = await import("./account");

// Every reason the billing server answers 409 with, as it words them.
test.each([
  ["you have the plan already", "Vous avez déjà l’abonnement."],
  [
    "a payment page is being opened: try again shortly",
    "Une page de paiement est en cours d’ouverture. Réessayez dans un instant.",
  ],
  [
    "you have a subscription already: change it on the billing portal",
    "Vous avez déjà un abonnement. Modifiez-le avec «\u00a0Gérer les paiements\u00a0».",
  ],
  [
    "another change is being made: try again shortly",
    "Une autre modification est en cours. Réessayez dans un instant.",
  ],
  [
    "this workspace has a team plan already",
    "Cet espace de travail a déjà un abonnement d’équipe.",
  ],
  ["this workspace has no team plan", "Cet espace de travail n’a pas d’abonnement d’équipe."],
  [
    "take seats back before lowering their number",
    "Retirez des places à des membres avant d’en réduire le nombre.",
  ],
  [
    "the plan is renewing: try again once its payment is in",
    "L’abonnement est en cours de renouvellement. Réessayez une fois le paiement reçu.",
  ],
  [
    "the payment for more seats was declined",
    "Votre carte a été refusée et rien n’a changé. Pour en utiliser une autre, ouvrez «\u00a0Factures et carte\u00a0», puis réessayez.",
  ],
  [
    "the payment for more seats did not go through",
    "Le paiement des places supplémentaires n’a pas abouti.",
  ],
  ["every seat is taken", "Toutes les places sont prises."],
  [
    "the payment for seats added earlier is not in yet: try again shortly",
    "Le paiement des places ajoutées précédemment n’est pas encore arrivé. Réessayez dans un instant.",
  ],
  [
    "set the number back to 3 first, which is free, then add seats",
    "Remettez d’abord le nombre de places à 3 (c’est gratuit), puis ajoutez-en.",
  ],
])("says in French why: %s", (reason, said) => {
  expect(refusal(new ApiError(reason, 409, null), "plan")).toBe(said);
});
