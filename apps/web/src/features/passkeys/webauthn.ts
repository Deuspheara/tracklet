/** The browser's passkey API, fed with and answering the server's JSON (base64url for bytes). */

type Json = Record<string, unknown>;
type Described = { id: string } & Json;

/** Passkeys need the API and a page on a name: an address made of numbers cannot have one. */
export const passkeysSupported = () =>
  typeof window.PublicKeyCredential === "function" && !/^[\d.]+$|:/.test(window.location.hostname);

const bytes = (text: string) =>
  Uint8Array.from(atob(text.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));

const text = (buffer: ArrayBuffer) =>
  btoa(String.fromCharCode(...new Uint8Array(buffer)))
    .replace(/\+/g, "-")
    .replace(/\//g, "_")
    .replace(/=+$/, "");

const described = (list: Described[] | undefined) =>
  list?.map((each) => ({ ...each, id: bytes(each.id) }));

export async function createCredential(options: Json) {
  const asked = options.publicKey as Json & {
    challenge: string;
    user: Described;
    excludeCredentials?: Described[];
  };
  const made = (await navigator.credentials.create({
    publicKey: {
      ...asked,
      challenge: bytes(asked.challenge),
      user: { ...asked.user, id: bytes(asked.user.id) },
      excludeCredentials: described(asked.excludeCredentials),
    } as unknown as PublicKeyCredentialCreationOptions,
  })) as PublicKeyCredential;
  const response = made.response as AuthenticatorAttestationResponse;
  return {
    ...answer(made),
    response: {
      attestationObject: text(response.attestationObject),
      clientDataJSON: text(response.clientDataJSON),
      transports: response.getTransports?.(),
    },
  };
}

export async function askCredential(options: Json) {
  const asked = options.publicKey as Json & {
    challenge: string;
    allowCredentials?: Described[];
  };
  const found = (await navigator.credentials.get({
    publicKey: {
      ...asked,
      challenge: bytes(asked.challenge),
      allowCredentials: described(asked.allowCredentials),
    } as unknown as PublicKeyCredentialRequestOptions,
  })) as PublicKeyCredential;
  const response = found.response as AuthenticatorAssertionResponse;
  return {
    ...answer(found),
    response: {
      authenticatorData: text(response.authenticatorData),
      clientDataJSON: text(response.clientDataJSON),
      signature: text(response.signature),
      userHandle: response.userHandle ? text(response.userHandle) : null,
    },
  };
}

const answer = (credential: PublicKeyCredential) => ({
  id: credential.id,
  rawId: text(credential.rawId),
  type: credential.type,
  extensions: credential.getClientExtensionResults(),
});
