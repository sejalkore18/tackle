import type { NextRequest } from "next/server";
import { workspaceId } from "../../../../../lib/model";
import { sessionUser } from "../../../../../server/auth";
import { backupFilename } from "../../../../../server/backup";
import { backupWorkspace } from "../../../../../server/database";
import { handle, privateHeaders } from "../../../../../server/http";
export const runtime = "nodejs";
export const dynamic = "force-dynamic";
export async function GET(
  request: NextRequest,
  context: { params: Promise<{ id: string }> },
) {
  return handle(async () => {
    const { name, json } = await backupWorkspace(
      await sessionUser(request),
      workspaceId.parse((await context.params).id),
    );
    return new Response(json, {
      headers: {
        ...privateHeaders,
        "Content-Type": "application/json; charset=utf-8",
        "Content-Disposition": `attachment; filename="${backupFilename(name)}"`,
        "X-Content-Type-Options": "nosniff",
      },
    });
  });
}
