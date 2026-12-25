// Nghi thức WebAuthn phía trình duyệt cho Passkey ES256.
import { apiFetch, jsonBody, setCsrfToken } from "./client";
import type { AuthStageResp } from "./types";

interface LoginStart { challenge: string; allow_credentials: string[] }
interface RegisterStart { challenge: string; rp_id: string; rp_name: string }

/** Chỉ có trong ngữ cảnh an toàn (HTTPS hoặc localhost). */
export const passkeySupported = () => typeof window !== "undefined" && !!window.PublicKeyCredential;

function toBytes(b64url: string) {
  const raw = atob(b64url.replace(/-/g, "+").replace(/_/g, "/"));
  const out = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) out[i] = raw.charCodeAt(i);
  return out;
}

function toB64url(buf: ArrayBuffer): string {
  const raw = String.fromCharCode(...new Uint8Array(buf));
  return btoa(raw).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

const post = <T>(path: string, body?: unknown) =>
  apiFetch<T>(`/api/auth/passkeys/${path}`, { method: "POST", body: body === undefined ? undefined : jsonBody(body) });

const credential = (id: string): PublicKeyCredentialDescriptor => ({ type: "public-key", id: toBytes(id) });

export async function passkeyLogin(): Promise<AuthStageResp> {
  const start = await post<LoginStart>("login/start");
  const cred = (await navigator.credentials.get({
    publicKey: { challenge: toBytes(start.challenge), allowCredentials: start.allow_credentials.map(credential) },
  })) as PublicKeyCredential;
  const res = cred.response as AuthenticatorAssertionResponse;
  const r = await post<AuthStageResp>("login/finish", {
    cred_id: toB64url(cred.rawId),
    authenticator_data_b64: toB64url(res.authenticatorData),
    client_data_json_b64: toB64url(res.clientDataJSON),
    signature_b64: toB64url(res.signature),
  });
  setCsrfToken(r.csrf_token);
  return r;
}

/** `existing`: mã Passkey đã đăng ký, để thiết bị không ghi đè khóa cũ. */
export async function passkeyRegister(label: string, existing: string[] = []): Promise<void> {
  const start = await post<RegisterStart>("register/start");
  const cred = (await navigator.credentials.create({
    publicKey: {
      challenge: toBytes(start.challenge),
      rp: { id: start.rp_id, name: start.rp_name },
      user: { id: new TextEncoder().encode("cascade-owner"), name: "cascade", displayName: "Chủ Workspace" },
      pubKeyCredParams: [{ type: "public-key", alg: -7 }],
      excludeCredentials: existing.map(credential),
      authenticatorSelection: { residentKey: "preferred", userVerification: "preferred" },
    },
  })) as PublicKeyCredential;
  const res = cred.response as AuthenticatorAttestationResponse;
  const spki = res.getPublicKey();
  if (!spki) throw new Error("Trình duyệt không trả khóa công khai. Hãy cập nhật trình duyệt.");
  await post("register/finish", {
    label,
    cred_id: toB64url(cred.rawId),
    public_key_spki_b64: toB64url(spki),
    client_data_json_b64: toB64url(res.clientDataJSON),
  });
}
