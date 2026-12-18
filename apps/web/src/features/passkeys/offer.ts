/** Whether to offer a passkey: asked for by a sign-in by mail, refused for good per account. */
const ASKED = "tracklet.passkeyOffer";
const refused = (account: string) => `tracklet.passkeyOffer.${account}`;

export const offerPasskey = () => sessionStorage.setItem(ASKED, "1");

export const offerWanted = (account: string) =>
  sessionStorage.getItem(ASKED) === "1" && localStorage.getItem(refused(account)) === null;

export function closeOffer(account: string) {
  sessionStorage.removeItem(ASKED);
  localStorage.setItem(refused(account), "refused");
}
