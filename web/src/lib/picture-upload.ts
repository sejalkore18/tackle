import { api, post } from "./client";
import {
  chunkSize,
  dimensionsError,
  maxPng,
  newPictureId,
  pngSize,
  tooLargeToSave,
} from "./pictures";

/** A picture added in the editor. It exists only in this tab until saved. */
export interface NewPicture {
  id: string;
  upload: string;
  width: number;
  height: number;
  png: Blob;
  url: string;
}

async function toPng(file: Blob): Promise<Uint8Array> {
  const bytes = new Uint8Array(await file.arrayBuffer());
  // PNG data is kept byte for byte, preserving full-resolution RGBA.
  if (pngSize(bytes)) return bytes;
  let bitmap: ImageBitmap;
  try {
    bitmap = await createImageBitmap(file, {
      premultiplyAlpha: "none",
      colorSpaceConversion: "none",
    });
  } catch {
    throw new Error("Could not read this picture. Use a PNG, JPEG, or GIF.");
  }
  const error = dimensionsError(bitmap.width, bitmap.height);
  if (error) throw new Error(error);
  const canvas = document.createElement("canvas");
  canvas.width = bitmap.width;
  canvas.height = bitmap.height;
  canvas.getContext("2d")?.drawImage(bitmap, 0, 0);
  bitmap.close();
  const png = await new Promise<Blob | null>((resolve) =>
    canvas.toBlob(resolve, "image/png"),
  );
  if (!png) throw new Error("Could not encode this picture as PNG.");
  return new Uint8Array(await png.arrayBuffer());
}

/** Applies native picture limits and returns a draft-only picture. */
export async function preparePicture(file: Blob): Promise<NewPicture> {
  const bytes = await toPng(file);
  const size = pngSize(bytes)!;
  const error = dimensionsError(size.width, size.height);
  if (error) throw new Error(error);
  if (bytes.length > maxPng) throw new Error(tooLargeToSave);
  const png = new Blob([bytes as BlobPart], { type: "image/png" });
  return {
    id: newPictureId(),
    upload: crypto.randomUUID(),
    ...size,
    png,
    url: URL.createObjectURL(png),
  };
}

function base64(bytes: Uint8Array) {
  let text = "";
  for (let i = 0; i < bytes.length; i += 0x8000)
    text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(text);
}

/** Stages a picture on the server in chunks below the request-size limit. */
export async function uploadPicture(workspace: string, picture: NewPicture) {
  const data = base64(new Uint8Array(await picture.png.arrayBuffer()));
  const total = Math.ceil(data.length / chunkSize);
  for (let index = 0; index < total; index++)
    await api(
      `/workspaces/${workspace}/uploads`,
      post({
        upload: picture.upload,
        index,
        total,
        data: data.slice(index * chunkSize, (index + 1) * chunkSize),
      }),
    );
}
