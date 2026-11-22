import type { Db } from "mongodb";

// The caller holds the workspace lifecycle write fence on a separate session.
// Permanent deletion must acquire the same fence before it can drop the database.
export const pictureHeaderIndex = "picture_headers_v1";
export const pictureHeaderKeys = {
  issue_id: 1,
  _id: 1,
  id: 1,
  width: 1,
  height: 1,
  base64_sha256: 1,
} as const;
export function indexPictureHeaders(db: Db) {
  return db
    .collection("pictures")
    .createIndex(pictureHeaderKeys, { name: pictureHeaderIndex });
}
