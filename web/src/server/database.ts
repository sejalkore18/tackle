import {
  BSON,
  MongoClient,
  ObjectId,
  type ClientSession,
  type Document,
} from "mongodb";
import { indexPictureHeaders } from "./picture-index";
import { AppError } from "../lib/errors";
import {
  workspaceId,
  type Mutation,
  type MutationResult,
  type WorkspaceSnapshot,
  type WorkspaceSummary,
} from "../lib/model";
import { decodePicture, members, restore, type Records } from "./records";
import {
  chunkSize,
  maxChunks,
  maxEncoded,
  tooLarge,
  tooLargeToSave,
} from "../lib/pictures";
import { applyMutation, copyProjectRecords } from "./mutations";
import { nativeBackup } from "./backup";
import { isDeepStrictEqual } from "node:util";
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
    .find({}, { session })
    .toArray();
  return { metadata, projects, issues, pictures };
}
// A snapshot session keeps authorization and all three record streams at one
// cluster time. $unionWith streams individual records without a 16 MiB workspace envelope.
async function readSnapshot(
  client: MongoClient,
  session: ClientSession,
  id: string,
  metadata: Document,
  full: boolean,
) {
  const picturePipeline: Document[] = full
    ? []
    : [
        { $sort: { issue_id: 1 } },
        { $project: { id: 1, issue_id: 1, width: 1, height: 1 } },
      ];
  const wrap = (kind: string) => ({
    $project: { _id: 0, kind: { $literal: kind }, record: "$$ROOT" },
  });
  const rows = client
    .db(id)
    .collection("projects")
    .aggregate(
      [
        wrap("projects"),
        { $unionWith: { coll: "issues", pipeline: [wrap("issues")] } },
        {
          $unionWith: {
            coll: "pictures",
            pipeline: [...picturePipeline, wrap("pictures")],
          },
        },
      ],
      { session },
    );
  const records: Records = { metadata, projects: [], issues: [], pictures: [] };
  for await (const row of rows)
    records[row.kind as "projects" | "issues" | "pictures"].push(row.record);
  return records;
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
// Native membership changes can leave the content revision intact.
function workspaceVersion(metadata: Document) {
  return typeof metadata.revision === "string"
    ? createHash("sha256").update(BSON.serialize(metadata)).digest("hex")
    : null;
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
export async function loadWorkspace(
  username: string,
  id: string,
  { current, verifyPictures }: WorkspaceLoadOptions = {},
) {
  const client = await database();
  return client.withSession({ snapshot: true }, async (session) => {
    const metadata = await authorize(client, session, username, id);
    const loadVersion = workspaceVersion(metadata);
    if (!verifyPictures && loadVersion && loadVersion === current) return;
    const pictureContents = verifyPictures ? "full" : "metadata";
    const records = await readSnapshot(
      client,
      session,
      id,
      metadata,
      !!verifyPictures,
    );
    return { ...restore(id, records, pictureContents), loadVersion };
  });
}
/** Native-format backup of the confirmed workspace, read at one cluster time. */
export async function backupWorkspace(username: string, id: string) {
  const client = await database();
  return client.withSession({ snapshot: true }, async (session) => {
    const metadata = await authorize(client, session, username, id);
    const records = await readSnapshot(client, session, id, metadata, true);
    return { name: String(metadata.name), json: nativeBackup(id, records) };
  });
}
const ownerHash = (username: string) =>
  createHash("sha256").update(username).digest("hex");
const ownerOnly = () =>
  new AppError("Only the workspace owner can permanently delete it.", 403);
async function prepareLifecycle(client: MongoClient) {
  try {
    await accountDb(client).createCollection("workspace_lifecycle");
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
// Drop the database, then finalize the receipt. Both steps are idempotent, so
// a retry after any partial failure finishes the deletion.
async function finishDeletion(client: MongoClient, id: string) {
  try {
    await client.db(id).dropDatabase();
  } catch {
    throw new AppError(
      "Workspace access was revoked, but its database deletion is pending. Retry Delete workspace to finish.",
      503,
    );
  }
  try {
    await accountDb(client)
      .collection<MongoRecord>("workspace_lifecycle")
      .updateOne({ _id: id }, { $set: { pending: false } });
  } catch {
    throw new AppError(
      "The database was deleted, but its deletion receipt still needs to be finalized. Retry deletion.",
      503,
    );
  }
}
/**
 * Permanently delete a workspace with native semantics: owner-only, no backup.
 * One transaction writes the content-free receipt that fences stale clients,
 * marks the metadata deleting, and revokes every membership; then the database
 * is dropped. A receipt left pending by the same owner resumes on retry.
 */
export async function deleteWorkspace(
  username: string,
  id: string,
  confirmation: string,
) {
  workspaceId.parse(id);
  const client = await database();
  await prepareLifecycle(client);
  const hash = ownerHash(username);
  await transaction(async (c, session) => {
    const lifecycle = accountDb(c).collection<MongoRecord>(
      "workspace_lifecycle",
    );
    const receipt = await lifecycle.findOne({ _id: id }, { session });
    if (receipt?.deleted === true) {
      if (receipt.owner_hash !== hash) throw ownerOnly();
    } else {
      const metadata = await c
        .db(id)
        .collection("workspace_metadata")
        .findOne({ _id: id as never, workspace_id: id }, { session });
      if (!metadata)
        throw new AppError(
          "This workspace is unavailable or has been deleted.",
          403,
        );
      if (members(metadata)[0] !== username) throw ownerOnly();
      if (confirmation.trim() !== metadata.name)
        throw new AppError(
          "Type the workspace name exactly to confirm deletion.",
        );
      await lifecycle.updateOne(
        { _id: id },
        { $set: { deleted: true, pending: true, owner_hash: hash } },
        { session, upsert: true },
      );
      await c
        .db(id)
        .collection("workspace_metadata")
        .updateOne(
          { _id: id as never },
          { $set: { deleting: true } },
          { session },
        );
    }
    await accountDb(c)
      .collection("user_workspaces")
      .updateMany(
        { workspace_ids: id },
        { $pull: { workspace_ids: id as never } },
        { session },
      );
  });
  await finishDeletion(client, id);
}
/** Finish this owner's interrupted deletions, as native does at sign-in. */
export async function resumeWorkspaceDeletions(username: string) {
  const client = await database();
  const pending = await accountDb(client)
    .collection<MongoRecord>("workspace_lifecycle")
    .find(
      { owner_hash: ownerHash(username), deleted: true, pending: true },
      { projection: { _id: 1 } },
    )
    .toArray();
  for (const { _id } of pending)
    if (workspaceId.safeParse(_id).success)
      await deleteWorkspace(username, _id, "");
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
    await indexPictureHeaders(db);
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
): Promise<MutationResult> {
  return transaction(async (client, session) => {
    const metadata = await authorize(client, session, username, id),
      db = client.db(id);
    const source = await readRecords(client, session, id, metadata);
    const original = {
      ...restore(id, source),
      loadVersion: workspaceVersion(metadata),
    }; // Validate every saved record before mutation.
    const receiptId = `${username}:${requestId}`;
    const receipts = db.collection<MongoRecord>("web_mutations");
    const receipt = await receipts.findOne({ _id: receiptId }, { session });
    if (receipt)
      return { ...original, committedRevision: receipt.revision ?? null };
    if ((metadata.revision ?? null) !== revision)
      throw new AppError(
        "This workspace changed on another device. Reload, then reopen your preserved draft and review it before saving.",
        409,
      );
    let changed: Records;
    const uploads = await stagedPictures(db, session, username, operation);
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
    } else if (operation.type === "removeMember") {
      // Native rules: only the owner removes collaborators; the owner stays.
      // Issues assigned to the removed user are left unchanged.
      if (metadata.username !== username)
        throw new AppError(
          "Only the workspace owner can remove collaborators.",
          403,
        );
      if (operation.username === metadata.username)
        throw new AppError("The workspace owner cannot be removed.");
      changed = {
        ...source,
        metadata: {
          ...metadata,
          owner: metadata.username,
          collaborators: metadata.collaborators.filter(
            (n: string) => n !== operation.username,
          ),
        },
      };
      await accountDb(client)
        .collection("user_workspaces")
        .updateOne(
          { username: operation.username },
          { $pull: { workspace_ids: id as never } },
          { session },
        );
    } else
      changed = applyMutation(
        id,
        source,
        operation,
        Math.floor(Date.now() / 1000),
        uploads,
      );
    const changes = (["projects", "issues", "pictures"] as const).map(
      (name) => {
        const old = new Map(source[name].map((row) => [row._id, row]));
        const writes = changed[name].flatMap((row) => {
          const previous = old.get(row._id);
          old.delete(row._id);
          return previous === row || isDeepStrictEqual(previous, row)
            ? []
            : [row];
        });
        return { name, writes, removed: [...old.keys()] };
      },
    );
    if (
      isDeepStrictEqual(source.metadata, changed.metadata) &&
      changes.every((c) => !c.writes.length && !c.removed.length)
    )
      return original;
    // Fence against native permanent deletion. Never upsert workspace metadata;
    // a tombstone or missing workspace cannot be recreated by a stale web client.
    await accountDb(client)
      .collection<MongoRecord>("workspace_lifecycle")
      .updateOne(
        { _id: id, deleted: { $ne: true } },
        { $inc: { generation: 1 }, $setOnInsert: { deleted: false } },
        { session, upsert: true },
      );
    for (const { name, writes, removed } of changes) {
      if (!writes.length && !removed.length) continue;
      await db.collection<MongoRecord>(name).bulkWrite(
        [
          ...writes.map((row) => ({
            replaceOne: {
              filter: { _id: row._id },
              replacement: row,
              upsert: true,
            },
          })),
          ...(removed.length
            ? [{ deleteMany: { filter: { _id: { $in: removed } } } }]
            : []),
        ],
        { session },
      );
    }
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
      {
        _id: receiptId,
        created_at: new Date(),
        revision: changed.metadata.revision,
      },
      { session },
    );
    if (uploads.size)
      await db
        .collection<MongoRecord>(uploadCollection)
        .deleteMany(
          { username, upload: { $in: [...uploads.keys()] } },
          { session },
        );
    return {
      ...restore(id, changed, "metadata"),
      loadVersion: workspaceVersion(changed.metadata),
    };
  });
}
/**
 * Copy a project into another workspace the user belongs to, in one
 * transaction across both databases. The source is only read. A repeated
 * request ID returns the original copy instead of creating another.
 */
export function copyProject(
  username: string,
  sourceId: string,
  projectId: string,
  targetId: string,
  key: string,
  requestId: string,
): Promise<{ workspace: string; project: string }> {
  return transaction(async (client, session) => {
    if (sourceId === targetId)
      throw new AppError("Choose a different workspace.");
    const sourceMetadata = await authorize(client, session, username, sourceId),
      targetMetadata = await authorize(client, session, username, targetId);
    const source = await readRecords(client, session, sourceId, sourceMetadata),
      target = await readRecords(client, session, targetId, targetMetadata);
    restore(sourceId, source);
    restore(targetId, target);
    const db = client.db(targetId),
      receipts = db.collection<MongoRecord>("web_mutations"),
      receiptId = `${username}:${requestId}`;
    const receipt = await receipts.findOne({ _id: receiptId }, { session });
    if (receipt) {
      if (typeof receipt.project !== "string")
        throw new AppError("This request was already used.", 409);
      return { workspace: targetId, project: receipt.project };
    }
    const copied = copyProjectRecords(source, projectId, targetId, target, key);
    await accountDb(client)
      .collection<MongoRecord>("workspace_lifecycle")
      .updateOne(
        { _id: targetId, deleted: { $ne: true } },
        { $inc: { generation: 1 }, $setOnInsert: { deleted: false } },
        { session, upsert: true },
      );
    const added = (name: "projects" | "issues" | "pictures") =>
      copied.records[name].slice(target[name].length) as MongoRecord[];
    for (const name of ["projects", "issues", "pictures"] as const)
      if (added(name).length)
        await db
          .collection<MongoRecord>(name)
          .insertMany(added(name), { session });
    copied.records.metadata.revision = new ObjectId().toHexString();
    const saved = await db
      .collection<MongoRecord>("workspace_metadata")
      .replaceOne(
        {
          _id: targetId,
          revision: targetMetadata.revision ?? { $exists: false },
          deleting: { $ne: true },
        },
        copied.records.metadata,
        { session },
      );
    if (!saved.matchedCount)
      throw new AppError("This workspace changed. Reload and try again.", 409);
    await receipts.insertOne(
      {
        _id: receiptId,
        created_at: new Date(),
        revision: copied.records.metadata.revision,
        project: copied.projectId,
      },
      { session },
    );
    return { workspace: targetId, project: copied.projectId };
  });
}
// New pictures arrive in chunks below the hosting request-size limit and stay
// staged per account until a saveIssue attaches them. Stale uploads expire.
const uploadCollection = "web_picture_uploads";
const uploadLifetime = 24 * 60 * 60 * 1000;
export async function stagePictureChunk(
  username: string,
  id: string,
  upload: string,
  index: number,
  total: number,
  data: string,
) {
  if (
    total < 1 ||
    total > maxChunks ||
    index >= total ||
    data.length > chunkSize ||
    !data.length
  )
    throw new AppError(tooLargeToSave, 413);
  return transaction(async (client, session) => {
    await authorize(client, session, username, id);
    // The same fence as saves, so a permanently deleted workspace is never recreated.
    await accountDb(client)
      .collection<MongoRecord>("workspace_lifecycle")
      .updateOne(
        { _id: id, deleted: { $ne: true } },
        { $inc: { generation: 1 }, $setOnInsert: { deleted: false } },
        { session, upsert: true },
      );
    const uploads = client.db(id).collection<MongoRecord>(uploadCollection);
    await uploads.deleteMany(
      { username, created_at: { $lt: new Date(Date.now() - uploadLifetime) } },
      { session },
    );
    await uploads.replaceOne(
      { _id: `${username}:${upload}:${index}` },
      { username, upload, index, total, data, created_at: new Date() },
      { session, upsert: true },
    );
  });
}
async function stagedPictures(
  db: ReturnType<MongoClient["db"]>,
  session: ClientSession,
  username: string,
  operation: Mutation,
) {
  const pictures = new Map<string, Document>();
  if (operation.type !== "saveIssue" || !operation.pictures) return pictures;
  for (const { upload } of operation.pictures.add) {
    const chunks = await db
      .collection<MongoRecord>(uploadCollection)
      .find({ username, upload }, { session, sort: { index: 1 } })
      .toArray();
    const total = chunks[0]?.total;
    if (
      !chunks.length ||
      chunks.length !== total ||
      chunks.some((c, i) => c.index !== i || c.total !== total)
    )
      throw new AppError(
        "A new picture did not finish uploading. Try saving again.",
        409,
      );
    const png_base64 = chunks.map((c) => c.data as string).join("");
    if (png_base64.length > maxEncoded) throw new AppError(tooLargeToSave, 413);
    const bytes = Buffer.from(png_base64, "base64");
    if (bytes.length < 24 || bytes.toString("base64") !== png_base64)
      throw new AppError("Pictures must be PNG images.");
    const picture: Document = {
      width: BigInt(bytes.readUInt32BE(16)),
      height: BigInt(bytes.readUInt32BE(20)),
      png_base64,
      base64_sha256: createHash("sha256").update(png_base64).digest("hex"),
    };
    try {
      decodePicture(picture); // Dimensions, size, and PNG structure.
    } catch {
      throw new AppError(
        dimensionsMessage(picture) || "Pictures must be valid PNG images.",
      );
    }
    pictures.set(upload, picture);
  }
  return pictures;
}
const dimensionsMessage = (picture: Document) => {
  const w = Number(picture.width),
    h = Number(picture.height);
  return w > 8192 || h > 8192 || w * h > 20_000_000 ? tooLarge : "";
};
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
