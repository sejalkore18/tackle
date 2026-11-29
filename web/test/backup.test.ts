import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { test } from "node:test";
import { backupFilename, nativeBackup } from "../src/server/backup";
import { id, nativeRecords } from "./fixtures";
// The Rust integration test loads this same file with native Tackle's validated
// loader, so both sides check one shared backup. UPDATE_BACKUP_FIXTURE=1 rewrites it.
const fixture = new URL(
  "../../tests/fixtures/web-workspace-backup.json",
  import.meta.url,
);
function backupRecords() {
  const r = nativeRecords(6);
  const png = readFileSync(
    new URL("../../assets/Tackle-mark.png", import.meta.url),
  );
  r.metadata.cycles = [
    { id: 15n, name: "Cycle 14", start: "2026-11-23", end: "2026-12-06" },
  ];
  r.issues[0].picture_ids = ["5:native-picture"];
  r.issues[9].completed_at = 1794100000n;
  r.pictures.push({
    _id: "5:native-picture",
    issue_id: "5",
    id: "native-picture",
    width: png.readUInt32BE(16),
    height: png.readUInt32BE(20),
    png_base64: png.toString("base64"),
  });
  return { r, png };
}
test("backups use native workspace.json with every record and full pictures", () => {
  const { r, png } = backupRecords();
  const text = nativeBackup(id, r);
  if (process.env.UPDATE_BACKUP_FIXTURE === "1") writeFileSync(fixture, text);
  assert.equal(text, readFileSync(fixture, "utf8"));
  const saved = JSON.parse(text);
  assert.equal(saved.version, 6);
  assert.equal(saved.next_id, 20);
  assert.deepEqual(saved.teamspaces, [
    {
      id: 1,
      name: "Studio",
      cycles: [
        { id: 15, name: "Cycle 14", start: "2026-11-23", end: "2026-12-06" },
      ],
    },
  ]);
  assert.equal(saved.projects.length, 3);
  assert.equal(saved.issues.length, 10);
  assert.equal(saved.issues[0].pictures[0].png_base64, png.toString("base64"));
  assert.equal(saved.issues[9].completed_at, 1794100000);
});
test("backups keep u64 record IDs exact and reject invalid data", () => {
  const r = nativeRecords();
  r.metadata.next_id = "9223372036854775806";
  assert.match(nativeBackup(id, r), /"next_id": 9223372036854775806,/);
  r.issues[0].title = "";
  assert.throws(() => nativeBackup(id, r), /Invalid/);
  assert.equal(
    backupFilename("Shared Projects!", new Date("2026-11-29T12:00:00Z")),
    "tackle-shared-projects-backup-2026-11-29.json",
  );
});
