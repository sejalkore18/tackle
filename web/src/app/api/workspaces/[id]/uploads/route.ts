import type { NextRequest } from "next/server";
import { z } from "zod";
import { workspaceId } from "../../../../../lib/model";
import { chunkSize, maxChunks } from "../../../../../lib/pictures";
import { sessionUser } from "../../../../../server/auth";
import { stagePictureChunk } from "../../../../../server/database";
import { body, checkOrigin, handle, json } from "../../../../../server/http";
export const runtime = "nodejs";
export const dynamic = "force-dynamic";
const chunk = z
  .object({
    upload: z.uuid(),
    index: z
      .number()
      .int()
      .min(0)
      .max(maxChunks - 1),
    total: z.number().int().min(1).max(maxChunks),
    data: z
      .string()
      .min(1)
      .max(chunkSize)
      .regex(/^[A-Za-z0-9+/]*={0,2}$/, "Invalid picture data."),
  })
  .strict();
/** Stages one base64 chunk of a new picture until an issue save attaches it. */
export async function POST(
  request: NextRequest,
  context: { params: Promise<{ id: string }> },
) {
  return handle(async () => {
    checkOrigin(request);
    const username = await sessionUser(request),
      id = workspaceId.parse((await context.params).id);
    const { upload, index, total, data } = chunk.parse(
      await body(request, chunkSize + 1000),
    );
    await stagePictureChunk(username, id, upload, index, total, data);
    return json({ upload, index });
  });
}
