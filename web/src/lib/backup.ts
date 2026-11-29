import { RequestError } from "./client";

/**
 * Download the server's confirmed native-format backup of a workspace. Resolves
 * with the filename only after the complete file has been received.
 */
export async function downloadBackup(workspaceId: string) {
  let response: Response;
  try {
    response = await fetch(`/api/workspaces/${workspaceId}/backup`, {
      cache: "no-store",
      credentials: "same-origin",
    });
  } catch {
    throw new RequestError(
      "You’re offline or the server is unreachable. No backup was downloaded.",
      0,
    );
  }
  if (!response.ok) {
    const result = await response.json().catch(() => ({}));
    throw new RequestError(
      result.error ?? "Could not create the backup.",
      response.status,
    );
  }
  let blob: Blob;
  try {
    blob = await response.blob();
  } catch {
    throw new RequestError(
      "The backup download was interrupted. No backup was saved.",
      0,
    );
  }
  const filename =
    /filename="([^"]+)"/.exec(
      response.headers.get("content-disposition") ?? "",
    )?.[1] ?? "tackle-backup.json";
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
  return filename;
}
