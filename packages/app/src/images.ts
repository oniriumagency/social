import { initCore } from "@social/core";
import { cleanImage } from "@social/core/images";
import type { CleanImage } from "@social/core/images";

import { ImageError } from "./errors.ts";

declare const prepared: unique symbol;

/**
 * Una imagen lista para subir. Solo la crea `prepareImage`, así que ninguna puede salir del
 * dispositivo sin limpiar (I-7).
 */
export type PreparedImage = Readonly<
  Pick<CleanImage, "bytes" | "type" | "width" | "height" | "cid" | "digest">
> & { readonly [prepared]: true };

/** Lados que se prueban, de más a menos. En el último, cualquier PNG cabe en 5 MB. */
const SIDES = [4096, 2048, 1024];
/** Las cámaras no pasan de aquí. Evita leer un vídeo entero por error. */
const MAX_FILE_BYTES = 100 * 1024 * 1024;

/**
 * Prepara la foto que eligió la persona: le quita la ubicación y los demás metadatos, y la
 * reduce si es demasiado grande. No avisa ni pregunta nada. Solo falla, con `ImageError`, si
 * el navegador no puede abrirla o no deja dibujarla.
 */
export async function prepareImage(file: Blob): Promise<PreparedImage> {
  await initCore();
  if (file.size > MAX_FILE_BYTES) throw new ImageError("E_IMAGE_UNREADABLE");
  const direct = tryClean(new Uint8Array(await file.arrayBuffer()));
  // Sin dibujarla no pierde calidad.
  if (direct?.faithful && direct.fits) return direct as unknown as PreparedImage;
  return redraw(file, isPhoto(direct?.type ?? file.type));
}

/** Lado de una foto de perfil: se ve pequeña y sale muchas veces. */
const AVATAR_SIDE = 512;

/** Como `prepareImage`, pero recorta el centro en un cuadrado pequeño. */
export async function prepareAvatar(file: Blob): Promise<PreparedImage> {
  await initCore();
  if (file.size > MAX_FILE_BYTES) throw new ImageError("E_IMAGE_UNREADABLE");
  // Si el navegador no deja dibujarla, sirve entera.
  if (!canvasIsFaithful()) return prepareImage(file);
  return redraw(file, isPhoto(file.type), AVATAR_SIDE);
}

const isPhoto = (type: string) => /jpe?g|hei[cf]/.test(type);

/** Nada si no es un formato de Social. El navegador quizá sepa abrirlo (HEIC, GIF, AVIF). */
function tryClean(bytes: Uint8Array): CleanImage | undefined {
  try {
    return cleanImage(bytes);
  } catch {
    return undefined;
  }
}

/** La dibuja derecha y con colores normales, y la guarda de nuevo. Con `square`, recortada. */
async function redraw(file: Blob, photo: boolean, square?: number): Promise<PreparedImage> {
  let picture: ImageBitmap;
  try {
    picture = await createImageBitmap(file);
  } catch (err) {
    throw new ImageError("E_IMAGE_UNREADABLE", err);
  }
  try {
    if (!canvasIsFaithful()) throw new ImageError("E_IMAGE_CANVAS_BLOCKED");
    const longest = Math.max(picture.width, picture.height);
    // Una foto no tiene partes transparentes. No todos los navegadores saben guardar WebP.
    const types = photo ? ["image/jpeg"] : ["image/png", "image/webp"];
    for (const side of square === undefined ? SIDES : [square]) {
      const canvas =
        square === undefined
          ? draw(picture, Math.min(1, side / longest))
          : drawSquare(picture, side);
      for (const type of types) {
        const blob = await encode(canvas, type);
        // También lo que escribe el navegador: Safari añade un EXIF.
        const image = blob && tryClean(new Uint8Array(await blob.arrayBuffer()));
        if (image?.fits) return image as unknown as PreparedImage;
      }
    }
    throw new ImageError("E_IMAGE_UNREADABLE");
  } finally {
    picture.close();
  }
}

function draw(picture: ImageBitmap, scale: number): HTMLCanvasElement {
  const size = (side: number) => Math.max(1, Math.round(side * scale));
  const { width, height } = picture;
  return paint(picture, { x: 0, y: 0, width, height }, size(width), size(height));
}

function drawSquare(picture: ImageBitmap, max: number): HTMLCanvasElement {
  const { width, height } = picture;
  const side = Math.min(width, height);
  const from = { x: (width - side) / 2, y: (height - side) / 2, width: side, height: side };
  return paint(picture, from, Math.min(side, max), Math.min(side, max));
}

function paint(
  picture: ImageBitmap,
  from: { x: number; y: number; width: number; height: number },
  width: number,
  height: number,
): HTMLCanvasElement {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext("2d");
  if (context === null) throw new ImageError("E_IMAGE_UNREADABLE");
  context.imageSmoothingQuality = "high";
  context.drawImage(picture, from.x, from.y, from.width, from.height, 0, 0, width, height);
  return canvas;
}

function encode(canvas: HTMLCanvasElement, type: string): Promise<Blob | null> {
  return new Promise((resolve) => {
    canvas.toBlob(resolve, type, 0.9);
  });
}

/**
 * Algunos navegadores cambian al azar lo que se lee de un dibujo, para que no sirva de huella
 * del equipo. La foto saldría estropeada.
 */
function canvasIsFaithful(): boolean {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 16;
  const context = canvas.getContext("2d");
  if (context === null) return false;
  context.fillStyle = "#336699";
  context.fillRect(0, 0, 16, 16);
  const { data } = context.getImageData(0, 0, 16, 16);
  return data.every((value, at) => value === [0x33, 0x66, 0x99, 0xff][at % 4]);
}
