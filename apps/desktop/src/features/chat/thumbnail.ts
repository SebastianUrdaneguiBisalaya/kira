/** Side of the preview of an attached image, in pixels. */
const SIZE = 64;

/**
 * A small preview of an image as a data URL. The image itself is not kept in the page: it goes to the
 * backend, and a few full-size ones would take a lot of memory here.
 *
 * # Errors
 *
 * Rejects if the file cannot be decoded as an image.
 */
export async function thumbnail(file: Blob): Promise<string> {
  const bitmap = await createImageBitmap(file);
  const scale = Math.min(1, SIZE / Math.max(bitmap.width, bitmap.height));
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(bitmap.width * scale));
  canvas.height = Math.max(1, Math.round(bitmap.height * scale));
  canvas.getContext("2d")?.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  bitmap.close();
  return canvas.toDataURL("image/png");
}
