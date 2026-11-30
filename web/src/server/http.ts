import { NextResponse, type NextRequest } from "next/server";
import { ZodError } from "zod";
import { AppError } from "../lib/errors";

export const privateHeaders = {
  "Cache-Control": "private, no-store, max-age=0",
  Vary: "Cookie",
  Pragma: "no-cache",
};
export function json(value: unknown, status = 200) {
  return NextResponse.json(value, { status, headers: privateHeaders });
}
export function checkOrigin(request: NextRequest) {
  const expected = process.env.TACKLE_APP_ORIGIN ?? request.nextUrl.origin;
  if (
    request.headers.get("origin") !== expected ||
    request.headers.get("sec-fetch-site") === "cross-site"
  )
    throw new AppError("This request did not originate from Tackle.", 403);
  if (!request.headers.get("content-type")?.startsWith("application/json"))
    throw new AppError("Expected a JSON request.", 415);
}
export async function body(request: NextRequest, limit = 2_000_000) {
  // Bound streamed input too; Content-Length alone is not trustworthy.
  const reader = request.body?.getReader();
  if (!reader) throw new AppError("Request is empty.");
  let length = 0;
  const chunks: Uint8Array[] = [];
  while (true) {
    const { value, done } = await reader.read();
    if (done) break;
    length += value.length;
    if (length > limit) {
      await reader.cancel();
      throw new AppError(
        `Request exceeds the ${(limit / 1_000_000).toFixed(0)} MB limit.`,
        413,
      );
    }
    chunks.push(value);
  }
  try {
    return JSON.parse(Buffer.concat(chunks).toString("utf8"));
  } catch {
    throw new AppError("Invalid JSON.");
  }
}
export async function handle(action: () => Promise<Response>) {
  try {
    return await action();
  } catch (error) {
    if (error instanceof AppError)
      return json({ error: error.message }, error.status);
    if (error instanceof ZodError)
      return json({ error: error.issues[0]?.message ?? "Invalid input." }, 400);
    // Driver errors may contain connection strings, hostnames, or private data.
    return json(
      {
        error:
          "Could not reach or update the database. Your changes were not confirmed. Check your connection and retry.",
      },
      503,
    );
  }
}
