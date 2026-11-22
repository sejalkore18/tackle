import {
  BSON,
  MongoClient,
  ObjectId,
  type ClientSession,
  type Document,
} from "mongodb";
import { AppError } from "../lib/errors";
import {
  workspaceId,
  type Mutation,
  type WorkspaceSnapshot,
  type WorkspaceSummary,
} from "../lib/model";
import { decodePicture, members, restore, type Records } from "./records";
import { applyMutation, equalRecords } from "./mutations";
import { createHash, randomUUID } from "node:crypto";
export interface MongoRecord extends Document {
  _id: string;
}

let connection: Promise<MongoClient> | undefined;
export function database() {
  if (!process.env.TACKLE_MONGODB_URI)
    throw new AppError(
      "The server needs TACKLE_MONGODB_URI. Configure it in Vercel or web/.env.local.",
      503,
    );
  connection ??= new MongoClient(process.env.TACKLE_MONGODB_URI, {
    maxPoolSize: 5,
    minPoolSize: 0,
    maxIdleTimeMS: 60_000,
    serverSelectionTimeoutMS: 10_000,
    connectTimeoutMS: 10_000,
    useBigInt64: true,
  })
    .connect()
    .catch((error) => {
      connection = undefined;
      throw error;
    });
  return connection;
}
export async function transaction<T>(
  operation: (client: MongoClient, session: ClientSession) => Promise<T>,
) {
  const client = await database();
  return client.withSession((session) =>
    session.withTransaction(() => operation(client, session), {
      readPreference: "primary",
      readConcern: { level: "snapshot" },
      writeConcern: { w: "majority" },
    }),
  );
}
const accountDb = (client: MongoClient) => client.db("tackle_users");
const accessDenied = () =>
  new AppError("You no longer have access to this workspace.", 403);

async function workspaceMetadata(
  client: MongoClient,
  session: ClientSession,
  username: string,
  id: string,
  summaryOnly = false,
) {
  const metadata = await client
    .db(id)
    .collection("workspace_metadata")
    .findOne(
      { _id: id as never, workspace_id: id, deleting: { $ne: true } },
      {
        session,
        projection: summaryOnly
          ? { username: 1, owner: 1, collaborators: 1, name: 1 }
          : undefined,
      },
    );
  if (!metadata)
    throw new AppError(
      "This workspace is unavailable or has been deleted.",
      403,
    );
  const names = members(metadata);
  if (metadata.collaborators !== undefined && !names.includes(username))
    throw accessDenied();
  return metadata;
}

async function authorize(
  client: MongoClient,
  session: ClientSession,
  username: string,
  id: string,
) {
  workspaceId.parse(id);
  const accounts = accountDb(client);
  const link = await accounts
    .collection("user_workspaces")
    .findOne(
      { username, workspace_ids: id },
      { session, collation: { locale: "simple" }, projection: { _id: 1 } },
    );
  if (!link) throw accessDenied();
  const receipt = await accounts
    .collection<MongoRecord>("workspace_lifecycle")
    .findOne({ _id: id, deleted: true }, { session, projection: { _id: 1 } });
  if (receipt) throw accessDenied();
  const metadata = await workspaceMetadata(client, session, username, id);
  // Legacy workspaces used account links as the membership source. Match native
  // migration semantics without rewriting legacy metadata during reads.
  if (metadata.collaborators === undefined) {
    const links = await accounts
      .collection("user_workspaces")
      .find({ workspace_ids: id }, { session, projection: { username: 1 } })
      .toArray();
    metadata.collaborators = [
      ...new Set(
        links.map((l) => l.username).filter((n) => n !== metadata.username),
      ),
    ];
    members(metadata);
  }
  return metadata;
}
async function readRecords(
  client: MongoClient,
  session: ClientSession,
  id: string,
  metadata: Document,
  pictureContents: "full" | "metadata",
): Promise<Records> {
  const db = client.db(id);
  // MongoDB does not support parallel operations on a transaction's session.
  const projects = await db
    .collection("projects")
    .find({}, { session })
    .toArray();
  const issues = await db.collection("issues").find({}, { session }).toArray();
  const pictures = await db
    .collection("pictures")
    .find(
      {},
      {
        session,
        projection:
          pictureContents === "metadata"
            ? { id: 1, issue_id: 1, width: 1, height: 1 }
            : undefined,
      },
    )
    .toArray();
  return { metadata, projects, issues, pictures };
}
export async function listWorkspaces(
  username: string,
): Promise<WorkspaceSummary[]> {
  return transaction(async (client, session) => {
    const link = await accountDb(client)
      .collection("user_workspaces")
      .findOne(
        { username },
        {
          session,
          collation: { locale: "simple" },
          projection: { workspace_ids: 1 },
        },
      );
    const ids = link?.workspace_ids ?? [];
    if (
      !Array.isArray(ids) ||
      ids.some((id) => !workspaceId.safeParse(id).success)
    )
      throw new AppError(
        "Invalid workspace membership data. Nothing was changed.",
        422,
      );
    const uniqueIds = [...new Set<string>(ids)];
    if (!uniqueIds.length) return [];
    const receipts = await accountDb(client)
      .collection<MongoRecord>("workspace_lifecycle")
      .find(
        { _id: { $in: uniqueIds }, deleted: true },
        { session, projection: { _id: 1 } },
      )
      .toArray();
    const deleted = new Set(receipts.map((r) => r._id));
    const result = [];
    for (const id of uniqueIds) {
      if (deleted.has(id)) continue;
      try {
        const m = await workspaceMetadata(client, session, username, id, true);
        result.push({ id, name: m.name });
      } catch (error) {
        if (!(error instanceof AppError && error.status === 403)) throw error;
      }
    }
    return result;
  });
}
type WorkspaceLoadOptions = {
  current?: string | null;
  verifyPictures?: boolean;
};
export function loadWorkspace(
  username: string,
  id: string,
): Promise<WorkspaceSnapshot>;
export function loadWorkspace(
  username: string,
  id: string,
  options: WorkspaceLoadOptions,
): Promise<WorkspaceSnapshot | undefined>;
export function loadWorkspace(
  username: string,
  id: string,
  { current, verifyPictures }: WorkspaceLoadOptions = {},
) {
  return transaction(async (client, session) => {
    const metadata = await authorize(client, session, username, id);
    // Native membership changes can leave the content revision intact.
    const loadVersion =
      typeof metadata.revision === "string"
        ? createHash("sha256").update(BSON.serialize(metadata)).digest("hex")
        : null;
    if (!verifyPictures && loadVersion && loadVersion === current) return;
    const pictureContents = verifyPictures ? "full" : "metadata";
    const records = await readRecords(
      client,
      session,
      id,
      metadata,
      pictureContents,
    );
    return { ...restore(id, records, pictureContents), loadVersion };
  });
}
export async function createWorkspace(
  username: string,
  name: string,
  requestId: string = randomUUID(),
) {
  // Collections must exist before the cross-database transaction on older Atlas
  // deployments. A failed transaction leaves only empty, unlinked collections.
  const id = createHash("sha256")
      .update(`${username}\0${requestId}`)
      .digest("hex")
      .slice(0, 24),
    client = await database(),
    db = client.db(id);
  if (
    await accountDb(client)
      .collection<MongoRecord>("workspace_lifecycle")
      .findOne({ _id: id, deleted: true })
  )
    throw new AppError("This workspace was permanently deleted.", 403);
  if (
    await db.collection<MongoRecord>("workspace_metadata").findOne({ _id: id })
  )
    return loadWorkspace(username, id);
  for (const collection of [
    "workspace_metadata",
    "projects",
    "issues",
    "pictures",
    "web_mutations",
  ]) {
    try {
      await db.createCollection(collection);
    } catch (error) {
      if (!(
        error &&
        typeof error === "object" &&
        "code" in error &&
        error.code === 48
      ))
        throw error;
    }
  }
  await transaction(async (c, session) => {
    if (
      await db
        .collection<MongoRecord>("workspace_metadata")
        .findOne({ _id: id }, { session })
    )
      return;
    await accountDb(c)
      .collection<MongoRecord>("workspace_lifecycle")
      .updateOne(
        { _id: id, deleted: { $ne: true } },
        { $setOnInsert: { deleted: false }, $inc: { generation: 1 } },
        { session, upsert: true },
      );
    await db.collection<MongoRecord>("workspace_metadata").insertOne(
      {
        _id: id,
        workspace_id: id,
        username,
        owner: username,
        collaborators: [],
        name,
        local_id: "1",
        next_id: "2",
        format_version: 5,
        revision: new ObjectId().toHexString(),
        project_order: [],
        issue_order: [],
      },
      { session },
    );
    await accountDb(c)
      .collection("user_workspaces")
      .updateOne(
        { username },
        { $setOnInsert: { username }, $addToSet: { workspace_ids: id } },
        { session, upsert: true },
      );
  });
  return loadWorkspace(username, id);
}
export function commitWorkspace(
  username: string,
  id: string,
  revision: string | null,
  operation: Mutation,
  requestId: string,
) {
  return transaction(async (client, session) => {
    const metadata = await authorize(client, session, username, id),
      db = client.db(id);
    const source = await readRecords(client, session, id, metadata, "full");
    restore(id, source); // Refuse every mutation if any saved record is malformed.
    const receiptId = `${username}:${requestId}`;
    const receipts = db.collection<MongoRecord>("web_mutations");
    if (await receipts.findOne({ _id: receiptId }, { session }))
      return restore(id, source);
    if ((metadata.revision ?? null) !== revision)
      throw new AppError(
        "This workspace changed on another device. Reload, then reopen your preserved draft and review it before saving.",
        409,
      );
    let changed: Records;
    if (operation.type === "addMember") {
      if (metadata.username !== username)
        throw new AppError(
          "Only the workspace owner can add collaborators.",
          403,
        );
      const exists = await accountDb(client)
        .collection("user_auth")
        .findOne({ username: operation.username }, { session });
      if (!exists) throw new AppError("No account has that username.");
      changed = {
        ...source,
        metadata: {
          ...metadata,
          owner: metadata.username,
          collaborators: [
            ...new Set([...metadata.collaborators, operation.username]),
          ].filter((n) => n !== metadata.username),
        },
      };
      await accountDb(client)
        .collection("user_workspaces")
        .updateOne(
          { username: operation.username },
          {
            $setOnInsert: { username: operation.username },
            $addToSet: { workspace_ids: id },
          },
          { session, upsert: true },
        );
    } else
      changed = applyMutation(
        id,
        source,
        operation,
        Math.floor(Date.now() / 1000),
      );
    if (equalRecords(source, changed)) return restore(id, source);
    // Fence against native permanent deletion. Never upsert workspace metadata;
    // a tombstone or missing workspace cannot be recreated by a stale web client.
    await accountDb(client)
      .collection<MongoRecord>("workspace_lifecycle")
      .updateOne(
        { _id: id, deleted: { $ne: true } },
        { $inc: { generation: 1 }, $setOnInsert: { deleted: false } },
        { session, upsert: true },
      );
    const syncCollection = async (
      name: string,
      old: Document[],
      next: Document[],
    ) => {
      const collection = db.collection<MongoRecord>(name),
        ids = new Set(next.map((r) => r._id));
      for (const r of old)
        if (!ids.has(r._id))
          await collection.deleteOne({ _id: r._id }, { session });
      for (const r of next) {
        const previous = old.find((o) => o._id === r._id);
        if (previous)
          await collection.replaceOne({ _id: r._id }, r, { session });
        else await collection.insertOne(r as MongoRecord, { session });
      }
    };
    await syncCollection("projects", source.projects, changed.projects);
    await syncCollection("issues", source.issues, changed.issues);
    await syncCollection("pictures", source.pictures, changed.pictures);
    changed.metadata.revision = new ObjectId().toHexString();
    const saved = await db
      .collection<MongoRecord>("workspace_metadata")
      .replaceOne(
        {
          _id: id,
          revision: metadata.revision ?? { $exists: false },
          deleting: { $ne: true },
        },
        changed.metadata,
        { session },
      );
    if (!saved.matchedCount)
      throw new AppError("This workspace changed. Reload and try again.", 409);
    await receipts.insertOne(
      { _id: receiptId, created_at: new Date() },
      { session },
    );
    return restore(id, changed);
  });
}
export function loadPicture(
  username: string,
  id: string,
  issueId: string,
  pictureId: string,
) {
  return transaction(async (client, session) => {
    await authorize(client, session, username, id);
    const db = client.db(id),
      key = `${issueId}:${pictureId}`;
    const issue = await db
      .collection<MongoRecord>("issues")
      .findOne(
        { _id: issueId, picture_ids: key },
        { session, projection: { _id: 1 } },
      );
    const picture =
      issue &&
      (await db
        .collection<MongoRecord>("pictures")
        .findOne({ _id: key, issue_id: issueId }, { session }));
    if (!picture) throw new AppError("Picture not found.", 404);
    return decodePicture(picture);
  });
}
