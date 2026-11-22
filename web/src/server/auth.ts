import { createHash, randomBytes } from "node:crypto";
import { hash, verify } from "@node-rs/argon2";
import type { Document } from "mongodb";
import type { NextRequest } from "next/server";
import { AppError } from "../lib/errors";
import { database } from "./database";
import type { MongoRecord } from "./database";

export const cookieName = "tackle_session";
const digest = (value: string) =>
  createHash("sha256").update(value).digest("hex");
let indexes: Promise<unknown> | undefined;
async function accounts() {
  const db = (await database()).db("tackle_users");
  indexes ??= (async () => {
    await Promise.all([
      db
        .collection("web_sessions")
        .createIndex({ expires_at: 1 }, { expireAfterSeconds: 0 }),
      db
        .collection("web_login_limits")
        .createIndex({ expires_at: 1 }, { expireAfterSeconds: 0 }),
      db.collection("user_auth").createIndex({ username: 1 }, { unique: true }),
      db
        .collection("user_workspaces")
        .createIndex({ username: 1 }, { unique: true }),
    ]);
  })().catch((error) => {
    indexes = undefined;
    throw error;
  });
  await indexes;
  return db;
}
export async function authenticate(
  request: NextRequest,
  username: string,
  password: string,
  create: boolean,
) {
  const db = await accounts();
  const window = Math.floor(Date.now() / 900_000);
  const ip = process.env.VERCEL
    ? (request.headers.get("x-vercel-forwarded-for") ?? "unknown")
    : "local";
  for (const key of [`account:${username}`, `ip:${ip}`]) {
    const limit = await db
      .collection<MongoRecord>("web_login_limits")
      .findOneAndUpdate(
        { _id: `${digest(key)}:${window}` },
        {
          $inc: { attempts: 1 },
          $setOnInsert: { expires_at: new Date((window + 1) * 900_000) },
        },
        { upsert: true, returnDocument: "after" },
      );
    if (Number(limit?.attempts) > (key.startsWith("ip:") ? 60 : 15))
      throw new AppError("Too many attempts. Try again in 15 minutes.", 429);
  }
  const users = db.collection("user_auth");
  const user = await users.findOne(
    { username },
    { collation: { locale: "simple" } },
  );
  if (create) {
    if (user)
      throw new AppError(
        "That username already exists. Sign in or choose another.",
        409,
      );
    const password_hash = await hash(password, {
      algorithm: 2 /* Argon2id */,
      memoryCost: 19456,
      timeCost: 2,
      parallelism: 1,
      outputLen: 32,
    });
    try {
      await users.insertOne({ username, password_hash });
    } catch (error) {
      if (
        typeof error === "object" &&
        error !== null &&
        "code" in error &&
        error.code === 11000
      )
        throw new AppError("That username already exists.", 409);
      throw error;
    }
  } else {
    // A valid dummy hash avoids a fast username-existence timing oracle.
    const stored =
      user?.password_hash ??
      "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHRzb21lc2FsdA$7MVNYvGpY5tx7SkGJWMK4IXYJKQcHhpuodTC5F/+47o";
    let valid = false;
    try {
      valid = await verify(stored, password);
    } catch {
      /* Invalid hashes fail closed. */
    }
    if (!user || !valid)
      throw new AppError("Incorrect username or password.", 401);
  }
  const token = randomBytes(32).toString("base64url"),
    expires = new Date(Date.now() + 30 * 86400_000);
  await db
    .collection<MongoRecord>("web_sessions")
    .insertOne({ _id: digest(token), username, expires_at: expires });
  return { token, expires };
}
export async function sessionUser(request: NextRequest) {
  const token = request.cookies.get(cookieName)?.value;
  if (!token || !/^[A-Za-z0-9_-]{43}$/.test(token))
    throw new AppError("Sign in to continue.", 401);
  const db = await accounts();
  const session = await db
    .collection<MongoRecord>("web_sessions")
    .findOne({ _id: digest(token), expires_at: { $gt: new Date() } });
  if (!session || typeof session.username !== "string")
    throw new AppError(
      "Your session expired. Sign in again; your drafts are preserved.",
      401,
    );
  return session.username;
}
export async function logout(request: NextRequest) {
  const token = request.cookies.get(cookieName)?.value;
  if (token)
    await (
      await accounts()
    )
      .collection<MongoRecord>("web_sessions")
      .deleteOne({ _id: digest(token) });
}
