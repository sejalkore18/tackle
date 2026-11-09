import { NextResponse, type NextRequest } from "next/server";
import { z } from "zod";
import {
  authenticate,
  cookieName,
  logout,
  sessionUser,
} from "../../../server/auth";
import {
  body,
  checkOrigin,
  handle,
  json,
  privateHeaders,
} from "../../../server/http";
export const runtime = "nodejs";
export const dynamic = "force-dynamic";
export async function GET(request: NextRequest) {
  return handle(async () => json({ username: await sessionUser(request) }));
}
export async function POST(request: NextRequest) {
  return handle(async () => {
    checkOrigin(request);
    const input = z
      .object({
        username: z.string().trim().min(1).max(256),
        password: z
          .string()
          .min(1)
          .max(1024)
          .refine((v) => !!v.trim(), "Enter a password."),
        create: z.boolean(),
      })
      .strict()
      .parse(await body(request));
    const { token, expires } = await authenticate(
      request,
      input.username,
      input.password,
      input.create,
    );
    const response = json({ username: input.username });
    response.cookies.set(cookieName, token, {
      httpOnly: true,
      secure: request.nextUrl.protocol === "https:",
      sameSite: "strict",
      path: "/",
      expires,
    });
    return response;
  });
}
export async function DELETE(request: NextRequest) {
  return handle(async () => {
    checkOrigin(request);
    await logout(request);
    const response = new NextResponse(null, {
      status: 204,
      headers: privateHeaders,
    });
    response.cookies.set(cookieName, "", {
      httpOnly: true,
      secure: request.nextUrl.protocol === "https:",
      sameSite: "strict",
      path: "/",
      maxAge: 0,
    });
    return response;
  });
}
