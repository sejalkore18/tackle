export class RequestError extends Error {
  constructor(
    message: string,
    public status: number,
  ) {
    super(message);
  }
}
export async function api<T>(path: string, options?: RequestInit): Promise<T> {
  let response: Response;
  try {
    response = await fetch(`/api${path}`, {
      ...options,
      headers: { "Content-Type": "application/json", ...options?.headers },
      cache: "no-store",
      credentials: "same-origin",
    });
  } catch {
    throw new RequestError(
      "You’re offline or the server is unreachable. Your draft has been kept. Reconnect and try again.",
      0,
    );
  }
  if (response.status === 204) return undefined as T;
  let result;
  try {
    result = await response.json();
  } catch {
    throw new RequestError(
      "The server returned an unexpected response. Your changes were not confirmed.",
      response.status,
    );
  }
  if (!response.ok)
    throw new RequestError(
      result.error ?? "The request failed.",
      response.status,
    );
  return result as T;
}
export const post = (value: unknown) => ({
  method: "POST",
  body: JSON.stringify(value),
});
export function readLocal<T>(key: string): T | null {
  const raw = localStorage.getItem(key);
  if (raw === null) return null;
  try {
    return JSON.parse(raw) as T;
  } catch {
    throw new Error(
      "Saved browser data is malformed and has been preserved. Clear it explicitly before saving new browser data.",
    );
  }
}

export function purgeUnavailableDrafts(
  username: string,
  workspaceIds: string[],
) {
  const prefix = `tackle:draft:${username}:`;
  const available = new Set(workspaceIds);
  for (const key of Object.keys(localStorage)) {
    if (!key.startsWith(prefix)) continue;
    const id = key.slice(prefix.length).split(":")[0];
    if (/^[a-f0-9]{24}$/.test(id) && !available.has(id))
      localStorage.removeItem(key);
  }
}
