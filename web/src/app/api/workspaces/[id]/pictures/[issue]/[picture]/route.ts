import type { NextRequest } from "next/server";
import { sessionUser } from "../../../../../../../server/auth";
import { loadPicture } from "../../../../../../../server/database";
import { handle, privateHeaders } from "../../../../../../../server/http";
import { recordId, workspaceId } from "../../../../../../../lib/model";
export const runtime = "nodejs";
export const dynamic = "force-dynamic";
export async function GET(
  request: NextRequest,
  context: { params: Promise<{ id: string; issue: string; picture: string }> },
) {
  return handle(async () => {
    const { id, issue, picture } = await context.params;
    const bytes = await loadPicture(
      await sessionUser(request),
      workspaceId.parse(id),
      recordId.parse(issue),
      picture,
    );
    return new Response(new Uint8Array(bytes), {
      headers: {
        ...privateHeaders,
        "Content-Type": "image/png",
        "Content-Disposition": "inline",
      },
    });
  });
}
