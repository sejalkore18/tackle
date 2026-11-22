// Usage: node --env-file=.env.local --import tsx scripts/migrate-picture-headers.ts <verified BSON backup directory>
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { BSON, MongoClient, type Document } from "mongodb";
import {
  indexPictureHeaders,
  pictureHeaderKeys,
  pictureHeaderIndex,
} from "../src/server/picture-index";
import { restore } from "../src/server/records";
import { workspaceId } from "../src/lib/model";

const root = process.argv[2];
const uri = process.env.TACKLE_MONGODB_URI;
if (!root || !uri)
  throw Error("Supply the BSON backup directory and TACKLE_MONGODB_URI.");
const manifest = BSON.EJSON.parse(
  readFileSync(join(root, "manifest.ejson"), "utf8"),
);
const entries: { db: string; name: string; count: number; sha256: string }[] =
  manifest.collections;
const ids = new Set<string>();
for (const entry of entries) {
  if (
    !(workspaceId.safeParse(entry.db).success || entry.db === "tackle_users") ||
    !/^[\w.-]+$/.test(entry.name)
  )
    throw Error("Invalid backup namespace.");
  const bytes = readFileSync(join(root, entry.db, entry.name + ".bson"));
  if (createHash("sha256").update(bytes).digest("hex") !== entry.sha256)
    throw Error("Backup verification failed.");
  if (entry.name === "workspace_metadata" && entry.count === 1)
    ids.add(entry.db);
}
if (
  !ids.size ||
  !entries.some((e) => e.db === "tackle_users" && e.name === "user_workspaces")
)
  throw Error("Expected a complete Tackle backup.");

const client = new MongoClient(uri, { useBigInt64: true });
let updated = 0;
let pictures = 0;

try {
  for (const id of ids) {
    const db = client.db(id);
    const rows = db.collection<Document & { _id: string }>("pictures");
    const count = await client.withSession((session) =>
      session.withTransaction(
        async () => {
          const metadata = await db
            .collection<Document & { _id: string }>("workspace_metadata")
            .findOne({ _id: id }, { session });
          if (
            !metadata ||
            metadata.deleting ||
            (await client
              .db("tackle_users")
              .collection<Document & { _id: string }>("workspace_lifecycle")
              .findOne({ _id: id, deleted: true }, { session }))
          )
            throw Error("Workspace changed or was deleted.");
          const projects = await db
            .collection("projects")
            .find({}, { session })
            .toArray();
          const issues = await db
            .collection("issues")
            .find({}, { session })
            .toArray();
          const attached = await rows.find({}, { session }).toArray();
          restore(id, { metadata, projects, issues, pictures: attached });
          const writes = attached.flatMap((row) => {
            const hash = createHash("sha256")
              .update(row.png_base64)
              .digest("hex");
            if (row.base64_sha256 === hash) return [];
            if (row.base64_sha256 !== undefined)
              throw Error("An existing picture digest is invalid.");
            return [
              {
                updateOne: {
                  filter: { _id: row._id },
                  update: { $set: { base64_sha256: hash } },
                },
              },
            ];
          });
          if (writes.length) await rows.bulkWrite(writes, { session });
          return { updated: writes.length, total: attached.length };
        },
        { readConcern: { level: "snapshot" }, writeConcern: { w: "majority" } },
      ),
    );
    // Atlas shared tiers do not expose collectionUUID on createIndexes. Fence
    // against permanent deletion while building the index outside the transaction.
    await client.withSession((session) =>
      session.withTransaction(async () => {
        await client
          .db("tackle_users")
          .collection<Document & { _id: string }>("workspace_lifecycle")
          .updateOne(
            { _id: id, deleted: { $ne: true } },
            { $inc: { generation: 1 }, $setOnInsert: { deleted: false } },
            { session, upsert: true },
          );
        if (
          !(await db
            .collection<Document & { _id: string }>("workspace_metadata")
            .findOne(
              { _id: id, deleting: { $ne: true } },
              { session, projection: { _id: 1 } },
            ))
        )
          throw Error("Workspace is unavailable.");
        await indexPictureHeaders(db);
      }),
    );
    const plan = await rows
      .find({}, { projection: pictureHeaderKeys })
      .sort({ issue_id: 1 })
      .hint(pictureHeaderIndex)
      .explain("executionStats");
    if (plan.executionStats.totalDocsExamined !== 0)
      throw Error("Picture header index verification failed.");
    updated += count.updated;
    pictures += count.total;
  }
  console.log(
    JSON.stringify({
      workspaces: ids.size,
      pictures,
      updated,
      verifiedIndexes: ids.size,
    }),
  );
} finally {
  await client.close();
}
