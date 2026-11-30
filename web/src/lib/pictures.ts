import { z } from "zod";

// Native limits from `src/pictures.rs`.
export const maxPictures = 8;
export const maxPng = 8 * 1024 * 1024;
export const maxEncoded = Math.ceil(maxPng / 3) * 4;
export const maxEncodedTotal = 32 * 1024 * 1024;
/** Upload chunks stay well under Vercel's 4.5 MB request body limit. */
export const chunkSize = 3_000_000;
export const maxChunks = Math.ceil(maxEncoded / chunkSize);

export const tooLarge =
  "This picture is too large. Use an image up to 8192 pixels per side and 20 megapixels.";
export const tooLargeToSave =
  "This picture is too large to save. Use a smaller image (up to 8 MB as PNG).";
export const tooMany =
  "An issue can contain up to 8 pictures (24 MB of PNG data in total).";

/** Native IDs are `<time hex>-<sequence hex>`; new web IDs use the same shape. */
export const pictureId = z
  .string()
  .regex(/^[0-9a-f]{1,32}-[0-9a-f]{1,16}$/, "Invalid picture identifier.");
export function newPictureId(now = Date.now()) {
  const random = crypto.getRandomValues(new Uint32Array(1))[0];
  return `${(BigInt(now) * 1_000_000n).toString(16)}-${random.toString(16)}`;
}

export function dimensionsError(width: number, height: number) {
  return !width ||
    !height ||
    width > 8192 ||
    height > 8192 ||
    width * height > 20_000_000
    ? tooLarge
    : null;
}

const signature = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
/** Width and height from a PNG's IHDR chunk, or null when it is not a PNG. */
export function pngSize(bytes: Uint8Array) {
  if (
    bytes.length < 24 ||
    signature.some((b, i) => bytes[i] !== b) ||
    String.fromCharCode(...bytes.subarray(12, 16)) !== "IHDR"
  )
    return null;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  return { width: view.getUint32(16), height: view.getUint32(20) };
}
